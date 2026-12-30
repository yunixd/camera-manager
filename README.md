# Camera Manager

A small macOS app for looking after a Canon EOS camera over USB.

This is an unofficial project. It is not affiliated with or endorsed by Canon.

![Camera Manager showing the shutter count, battery, card space, clock,
firmware and count history](docs/screenshot.png)

The screenshot shows sample data.

## Features

- Shutter count, with history and a life scale against the rated cycles
- Battery level and free space on the card
- Firmware version
- Camera clock sync with the Mac
- Attached lens name
- Maintenance log, with a cleaning reminder
- Settings from the menu bar (Command-comma)
- Warnings for a low battery and a nearly full card; the life scale changes
  color from 80% of the rated cycles
- CSV export

The only setting the app changes on the camera is the clock, when it differs
from the Mac by more than one second; this can be turned off in Settings. While reading, it switches the camera into remote
mode and switches it back afterwards. It never deletes or changes photos or
shooting settings. All data stays on your Mac.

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

## Release

1. Set the new version in `src-tauri/tauri.conf.json`, `Cargo.toml` and
   `package.json`, and commit.
2. Push a tag for it, for example `git tag v0.2.0 && git push origin v0.2.0`.

GitHub Actions then tests and builds the app, creates the release and updates
the cask in [yunixd/homebrew-tap](https://github.com/yunixd/homebrew-tap). It
writes to the tap with a deploy key stored in the `TAP_DEPLOY_KEY` secret.

## Data

History and the maintenance log are JSON files in
`~/Library/Application Support/dev.local.camera-manager/`.

## License

[MIT](LICENSE). Licenses of third-party software are included inside the app
bundle.
