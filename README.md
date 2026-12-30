# Camera Manager

A small macOS app for looking after a Canon EOS camera over USB.

This is an unofficial project. It is not affiliated with or endorsed by Canon.

![Camera Manager showing the lens, shutter count, shutter wear, battery, card
space, clock and firmware](docs/screenshot.png)

The screenshot shows sample data.

## Features

- Shutter count and wear against the rated cycles, with history
- Wear counted afresh after a shutter replacement
- A chart with a trend line and the month the rating would be reached
- Battery level and free space on the card
- Firmware version
- Camera clock sync with the Mac, automatic or on demand
- Attached lens name
- Owner name, artist and copyright stored in the camera, with a copyright
  template (on the Care tab)
- Serial number, partly hidden, so two bodies of one model are kept apart
- A short guide when the camera cannot be reached
- Maintenance log, with a cleaning reminder
- Settings from the menu bar (Command-comma): appearance, reading on connect,
  camera names, rated shutter life, shutter replacement and alert levels
- Warnings for a low battery and a nearly full card; the wear bar changes
  color from 80% of the rated cycles
- CSV export of the shutter history and the maintenance log

The app changes two things on the camera. It sets the clock when it differs from
the Mac by more than one second, which can be turned off in Settings, and it
stores the owner name, artist and copyright when you press Save. While reading,
it switches the camera into remote mode and switches it back afterwards. It never
deletes or changes photos or shooting settings. All data stays on your Mac.

## Requirements

- A Mac with Apple silicon
- A Canon EOS camera and a USB cable

## Supported cameras

The app is not tied to one model. It is meant for any Canon EOS camera that
supports Canon's remote operations over USB. Some models may not report every
value, such as the shutter count. The life scale knows the rated cycles of some
models; for others you can enter the number yourself.

So far it has been tested only on the EOS Kiss X4 (550D / Rebel T2i).

## Install

```sh
brew install yunixd/tap/camera-manager
```

After installing, run this once to add the app to Applications:

```sh
ln -sfn "$(brew --prefix)/opt/camera-manager/Camera Manager.app" /Applications/
```

Homebrew builds the app on your Mac, which takes a few minutes and needs the
Xcode command line tools. Node and Rust are installed for the build if they are
missing.

To update, run `brew update && brew upgrade camera-manager`.

## Use

Connect the camera and turn it on. It is read automatically. If the app reports that another
program is using the camera, quit that program (for example Photos or Image
Capture) and try again.

## Build from source

Tools are managed with [mise](https://mise.jdx.dev/). You also need the Xcode
command line tools.

```sh
mise install
mise run setup
mise run test   # no camera needed
mise run app    # target/release/bundle/macos/Camera Manager.app
```

`mise run shutter` reads the shutter count from the command line without
changing the clock or any other setting.

## Release

1. Set the new version in `src-tauri/tauri.conf.json`, `Cargo.toml` and
   `package.json`, and commit.
2. Push a tag for it, for example `git tag v0.2.0 && git push origin v0.2.0`.

GitHub Actions then runs the tests, creates the release and updates the formula
in [yunixd/homebrew-tap](https://github.com/yunixd/homebrew-tap). It writes to
the tap with a deploy key stored in the `TAP_DEPLOY_KEY` secret. The app itself
is not built there, so run `mise run test` and `mise run app` on a Mac first.

## Data

History, the maintenance log and the serial numbers that tell cameras apart are
JSON files in
`~/Library/Application Support/dev.local.camera-manager/`.

## License

[MIT](LICENSE).
