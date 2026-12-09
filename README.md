# TikTokBridge

**Control TikTok LIVE's vertical OBS output from Linux.**

TikTokBridge is an open-source Linux utility written in Rust. It connects to OBS Studio and controls the Aitum Vertical plugin, allowing creators to manage a separate vertical stream without interrupting existing horizontal broadcasts.

## Current features

- Connect to OBS Studio through OBS WebSocket.
- Check OBS connection status.
- Check Aitum Vertical streaming status.
- Start and stop the vertical stream.
- Configure the vertical streaming server and key.
- Terminal-based interface with persistent OBS connection.

## Requirements

- Linux
- OBS Studio
- OBS WebSocket
- [Aitum Vertical](https://github.com/Aitum/obs-vertical-canvas)
- Rust and Cargo

## Build

```bash
git clone https://github.com/khit404/TikTokBridge.git
cd TikTokBridge
cargo build --release
```

## Setup

1. Install OBS Studio.
2. Install Aitum Vertical.
3. Enable OBS WebSocket.
4. Launch TikTokBridge and connect to OBS.
5. Configure your vertical streaming destination.

You must already have a valid TikTok streaming server URL and stream key. TikTokBridge does not generate these credentials.

## Project status

TikTokBridge is in early development.

## License

MIT License. See [LICENSE](LICENSE).
