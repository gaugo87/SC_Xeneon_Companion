# Experimental voice assistant

[Home](../README.md) · [Settings](installation.md#advanced-settings) · [Local API](local-api.md)

The red button lets you control the dashboard and ask questions while the game stays in focus. Voice is off by default. It uses [OpenAI Realtime](https://developers.openai.com/api/docs/guides/realtime/) with a personal API key. API usage is billed separately from a ChatGPT subscription.

## Set up voice

1. Open **Advanced settings → AI**, enable the assistant and enter your OpenAI API key. The companion saves the key in Windows Credential Manager and obtains a temporary token for the voice connection.
2. Choose a **Voice**. The default is Marin. Allow microphone access, select a **Voice output** device and set the volume. **Test** plays a local tone. Save and ask a question to hear the selected voice. This setting routes the companion's replies independently of the game's audio.
3. Choose **Touch only** or assign a push-to-talk key unused by the game. The game can still receive that key. The shortcut works with the dashboard visible and Star Citizen in the foreground.
4. Save the settings. The red core appears in the centre of the instrument strip once the assistant is enabled and a key is stored. In the expanded view it moves to the header. If voice is unavailable, the instruments use the full width and the AI settings remain accessible.

![Voice assistant settings in English with an empty API key field and game commands disabled](images/voice-settings.png)

## Speak or interrupt

Tap the red core and speak when the red and white waveform appears. Pause or tap again to finish. With push-to-talk, hold the key while speaking and release it to send. Recording lasts up to 15 seconds. Tap during processing or playback to interrupt the exchange.

| Ready | Listening | Connecting or processing | Speaking |
| :---: | :---: | :---: | :---: |
| ![Red core](images/voice-idle.png) | ![Red core with a white waveform](images/voice-listening.png) | ![Amber core](images/voice-processing.png) | ![Turquoise waveform](images/voice-speaking.png) |

The button previews above use simulated audio. The waveform follows the voice level during listening and playback. The rings speed up while processing. Motion stops at rest and respects Windows reduced-motion settings.

## Ask for a view or an answer

| Request | Expected result |
| --- | --- |
| “Show my blueprints.” | Opens Blueprints with **Owned** selected. |
| “Show the blueprints added in the last game update.” | Opens **New** in Blueprints. Comparison requires two distinct game builds catalogued on the same channel. |
| “Show completed contracts.” | Opens successful contracts in the Journal. |
| “Show the last successful contract.” | Opens the most recent matching detail view. |
| “Show routes from here.” | Uses the available departure and cargo information. Specify a departure terminal and ship or free capacity if needed. Destination and budget are optional. |
| “Show me the stats for this ship model.” | Give a model name to open its stock data in Ships. If the current seat reports weapons, the panel compares each projectile against intact armor. Shields are excluded. The game does not report the targeted ship. |
| “All systems.” | Removes the system filter in the current supported view. |

Display requests, searches, filters and game commands are silent. The panel reports refusals. Ask a direct question or request a spoken answer to hear a concise response. Follow-up requests can use the current view and recent session context. The Realtime connection closes after 45 seconds of inactivity.

The companion checks spoken search terms against its local catalogues and the UEX data used by the current view. It preserves model numbers and RS values and asks for clarification when candidates are tied. This correction applies only to searches. A system filter can refine Mining, Prices or Equipment while keeping the selected item. Mining recalculates the site count and signatures.

In **Ships**, you can say the model number before or after the name. The companion checks the words against the local catalogue and can match similar pronunciations. It keeps model numbers and generation markers distinct. If several variants match, tap one of the suggested ships or repeat the request with its full designation.

## Privacy and game commands

OpenAI receives the recorded command, the embedded [runtime instructions](../ai/prompt.md) and relevant context or results, such as a reading, contract name or selected offers. Audio stays in memory during capture. The companion does not keep a permanent local voice recording. **Forget key** disables voice and removes the saved key.

**Allow all LIVE game commands without confirmation** grants access to actions exposed by the game, including those without a dashboard button. Each utterance can send one command. Ejection and self-destruct can execute without a second confirmation or long press. A recognition error can therefore affect gameplay. Leave this setting off if you only want navigation and information.

The companion rechecks the session, seat, availability and foreground window. Acceptance alone does not establish an in-game result. Touch controls and the local API keep their own confirmation rules.

The [interface tests](development.md) use a simulated microphone and local responses. They require no API key.
