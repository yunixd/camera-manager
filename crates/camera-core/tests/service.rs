#[path = "../../canon-ptp/tests/support/mod.rs"]
mod support;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;

use camera_core::{CameraService, PhotoError};
use canon_ptp::{Error, Transport, op};
use support::FakeCamera;

#[derive(Default)]
struct Usb {
    camera: FakeCamera,
    /// Connections currently held. Real USB allows only one.
    live: u32,
    opened: u32,
    /// Connections up to this number stopped answering (cable pulled)
    dead: u32,
}

struct Link(Rc<RefCell<Usb>>, u32);

impl Transport for Link {
    fn send(&mut self, bytes: &[u8]) -> Result<(), Error> {
        if self.1 <= self.0.borrow().dead {
            return Err(Error::Transport("gone".into()));
        }
        Transport::send(&mut &mut self.0.borrow_mut().camera, bytes)
    }
    fn receive(&mut self) -> Result<Vec<u8>, Error> {
        Transport::receive(&mut &mut self.0.borrow_mut().camera)
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.0.borrow_mut().live -= 1;
    }
}

type Service = CameraService<Link, Box<dyn FnMut() -> Result<Link, Error>>>;

fn service() -> (Service, Rc<RefCell<Usb>>) {
    let usb = Rc::new(RefCell::new(Usb {
        camera: FakeCamera::new(),
        ..Default::default()
    }));
    let shared = usb.clone();
    let connect: Box<dyn FnMut() -> Result<Link, Error>> = Box::new(move || {
        let mut usb = shared.borrow_mut();
        if usb.live > 0 {
            return Err(Error::Busy("already claimed".into()));
        }
        usb.live += 1;
        usb.opened += 1;
        let number = usb.opened;
        drop(usb);
        Ok(Link(shared.clone(), number))
    });
    (CameraService::new(connect), usb)
}

fn go() -> AtomicBool {
    AtomicBool::new(false)
}

#[test]
fn keeps_one_connection_for_listing_and_thumbnails() {
    let (mut service, usb) = service();
    let photos = service.photos(&go()).unwrap();
    service.thumbnail(photos[0].handle).unwrap();
    service.shooting_info(photos[0].handle).unwrap();
    assert_eq!(usb.borrow().opened, 1);
}

#[test]
fn releases_the_connection_before_reading_the_shutter_count() {
    let (mut service, usb) = service();
    service.photos(&go()).unwrap();
    // The fake has no EOS operations, so reaching "unsupported" means it connected
    let err = service.shutter_count(&go()).unwrap_err();
    assert!(matches!(err, Error::Unsupported(_)), "{err:?}");
    assert_eq!(usb.borrow().live, 0);
}

#[test]
fn forgets_the_list_after_a_connection_problem() {
    let (mut service, usb) = service();
    let photos = service.photos(&go()).unwrap();
    usb.borrow_mut().camera.broken_on = Some(op::GET_THUMB);
    assert!(service.thumbnail(photos[0].handle).is_err());
    assert_eq!(usb.borrow().live, 0);
    usb.borrow_mut().camera.broken_on = None;
    let err = service.thumbnail(photos[0].handle).unwrap_err();
    assert!(matches!(err, PhotoError::NotListed));
}

#[test]
fn identifies_the_camera_without_keeping_hold_of_it() {
    let (mut service, usb) = service();
    assert_eq!(service.identify().unwrap(), "Canon EOS Kiss X4");
    assert_eq!(usb.borrow().live, 0);
}

#[test]
fn identifying_uses_the_open_connection_and_keeps_the_list() {
    let (mut service, usb) = service();
    let photos = service.photos(&go()).unwrap();
    assert_eq!(service.identify().unwrap(), "Canon EOS Kiss X4");
    assert_eq!(usb.borrow().opened, 1);
    service.thumbnail(photos[0].handle).unwrap();
}

#[test]
fn identifying_reconnects_when_the_open_connection_is_dead() {
    let (mut service, usb) = service();
    let photos = service.photos(&go()).unwrap();
    usb.borrow_mut().dead = 1;
    assert_eq!(service.identify().unwrap(), "Canon EOS Kiss X4");
    assert_eq!((usb.borrow().opened, usb.borrow().live), (2, 0));
    let err = service.thumbnail(photos[0].handle).unwrap_err();
    assert!(matches!(err, PhotoError::NotListed));
}

#[test]
fn previews_a_jpeg_as_the_whole_file() {
    let (mut service, _usb) = service();
    let photos = service.photos(&go()).unwrap();
    let jpeg = photos.iter().find(|p| p.name.ends_with(".JPG")).unwrap();
    assert_eq!(service.preview(jpeg.handle).unwrap(), vec![1; 10]);
}
