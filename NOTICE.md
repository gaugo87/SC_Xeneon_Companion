# SC Xeneon Companion

Unofficial independent community project for Star Citizen. It is neither endorsed nor supported by Roberts Space Industries or Cloud Imperium Games. Intended for free, non-commercial use.

The desktop application links the unmodified sc-telemetry-client and sc-telemetry-proto crates from the [Star Citizen SDK release sc-5.0.4](https://github.com/cig-oss/starcitizen-sdk/releases/tag/sc-5.0.4). Copyright Cloud Imperium Games. See the [Developer Terms and Licence](https://github.com/cig-oss/starcitizen-sdk/blob/sc-5.0.4/LICENSE) and [SDK notices](https://github.com/cig-oss/starcitizen-sdk/blob/sc-5.0.4/NOTICE). The build copies those files to the installed application's licenses/starcitizen-sdk folder. The source tree references the SDK through Cargo. No StarDeck artwork is included.

The desktop client receives local telemetry and records selected game events in a local journal. The companion can also query UEX for public market data. If enabled, the experimental voice assistant sends audio, instructions and relevant context to OpenAI. Game commands by voice require a separate opt-in. See the [voice guide](docs/assistant.md) for details. Use Advanced settings and Forget for each channel to remove its saved telemetry passphrase from Windows Credential Manager. The voice API key has a separate removal control.
