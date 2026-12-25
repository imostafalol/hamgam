# Adding a feature ("add X")

Example: mirror the phone's clipboard.

1. **Protocol** (`crates/proto/src/msg.rs`): add a variant, e.g. `Clip { text: String }`. New fields on existing structs must be `#[serde(default)]`. Add a capability string in `lib.rs::caps`, e.g. `"clip"`.
2. **Phone core** (`crates/phone-core/src/lib.rs`): add a `Core::clip(&self, text)` that `broadcast`s it; announce the cap in `run_session`'s Hello; handle laptop→phone variants in `on_message` (and add a `Platform` method if Android must act).
3. **JNI** (`android.rs` + `Native.java` / `Bridge.java`): one `Java_ir_hamgam_Native_x` entry or one `Bridge` static callback. Payloads stay JSON strings.
4. **Android layer**: the listener/receiver that produces the event (keep it event-driven: receivers, observers, callbacks; never timers).
5. **Laptop engine** (`crates/client-core/src/lib.rs`): add an `Event` variant and map the message in `session()`.
6. **Windows app**: model change in `crates/desktop/src/lib.rs`, push to UI in `win/mod.rs::on_core`, render in `ui/app.js` (`hg.on` switch).
7. **Tests**: extend `crates/sim/tests/e2e.rs`. Run the same command CI uses before building: `cargo test --locked -p hamgam-proto -p hamgam-client -p hamgam-sim -p hamgam-desktop`.
8. **Release**: bump `version` in the root `Cargo.toml` and increment `android/build-number`, then `android/build.sh` and `windows/build.sh`. Use the same `keys/` so the APK updates in place.

Worked examples in the code: volume (`Msg::Volume*`, `Platform::volume/set_volume`, `VolumeWatch.java`, `Client::set_volume`, IPC `volume`) and mark-read (`Msg::SmsRead`, `Platform::sms_mark_read`, IPC `mark_read`, toast `a=read`). A cap a platform may lack (volume) is announced only when `Platform` reports support, and the client returns `None` from the setter when the phone lacks it.

Old peers ignore unknown messages, so phone and laptop can be updated one at a time; gate laptop UI on `hello.caps`.
