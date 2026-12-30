# Camera Manager

A small macOS app for looking after a Canon EOS camera over USB. It was built
for the EOS Kiss X4 (550D / Rebel T2i).

This is an unofficial project. It is not affiliated with or endorsed by Canon.

## Features

- Shutter count, with history and a life scale against the rated cycles
- Battery level and free space on the card
- Firmware version
- Camera clock sync with the Mac
- Maintenance log
- Warnings for a low battery and a nearly full card; the life scale changes
  color from 80% of the rated cycles
- CSV export

The only setting the app changes is the camera clock, when it differs from the
Mac by more than one second. While reading, it switches the camera into remote
mode and switches it back afterwards. It never deletes or changes photos or
shooting settings. All data stays on your Mac.

## Requirements

- A Mac with Apple silicon
- A Canon EOS camera and a USB cable

Only the EOS Kiss X4 has been tried. Other Canon EOS models may not work.

## Install

```sh
brew install --cask yunixd/tap/camera-manager
```

The app is not notarized by Apple, so macOS blocks it the first time:

1. Open Camera Manager and close the warning.
2. Open System Settings, then Privacy & Security.
3. Next to the message about Camera Manager, choose Open Anyway.

If you prefer not to do this, build the app from source.

## Use

Connect the camera, turn it on and press Read. If the app reports that another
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

## Data

History and the maintenance log are JSON files in
`~/Library/Application Support/dev.local.camera-manager/`.

## License

[MIT](LICENSE). Licenses of third-party software are included inside the app
bundle.
