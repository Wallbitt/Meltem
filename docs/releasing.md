# Making a release

Every step is started by hand, and nothing goes out by itself.

## Once: the key for updates

Installed apps only accept updates signed with this key. Whoever has it can send software to everybody who uses Meltem, and
if it's lost, installed apps can't be updated any more. It has nothing to do with Windows' warning about unknown publishers.

1. Make the key. It asks for a password.

   ```powershell
   npx --yes "@tauri-apps/cli@2.13.1" signer generate -w "$HOME\meltem-update.key"
   ```

2. Keep `meltem-update.key` and its password safe, with a copy somewhere else, such as a USB stick. They never go in the
   repository, on GitHub, in a chat or in an email.
3. `meltem-update.key.pub` is the public half. It goes into `SOURCE` in `src-tauri/src/update.rs`, with the address
   `https://github.com/Wallbitt/Meltem/releases/latest/download/latest.json`.

Do this before the first release. An app that was installed without the key can never update itself.

## Each time

1. Raise the version in `Cargo.toml` and `src-tauri/tauri.conf.json`. If the app talks to somebody new, update "What leaves
   your PC" in the README.
2. Run the tests on Windows (Actions, Tests, Run workflow). All of them have to pass.
3. Download the installer from that run. It's built from exactly the code that was tested.
4. Install it on a real PC over the version before, and look around.
5. Sign it for updates, on the PC that has the key. With another version, change the number in both places.

   ```powershell
   npx --yes "@tauri-apps/cli@2.13.1" signer sign -f "$HOME\meltem-update.key" --app-version 0.4.0 Meltem_0.4.0_x64-setup.exe
   ```

6. Check it and write `latest.json`:

   ```powershell
   node dev/release.mjs Meltem_0.4.0_x64-setup.exe "$HOME\meltem-update.key.pub"
   ```

7. Make a release on GitHub from the tested commit, with the tag `v0.4.0`. Add the installer and `latest.json`, and put the
   SHA-256 in the text.
8. Open the version before, and update it with the Update button.
