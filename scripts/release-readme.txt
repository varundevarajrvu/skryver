Skryver
Hold a key, speak, and your words land in the Windows app you're using.
Everything runs on this PC.

To start
1. Extract the whole zip first. Skryver can't run from inside it.
2. Run skryver.exe.
3. Windows may say "Windows protected your PC", because Skryver isn't signed
   with a paid certificate. Choose "More info", then "Run anyway". If Smart
   App Control is on, Windows blocks unsigned apps completely.
4. Wait for the status to say READY. The models take a while to load.
5. Click into any text box, hold F9, speak, and let go.

AI cleanup takes a minute or so to warm up after each start. Until then your
words are pasted without cleanup, and the status says so.

If the text doesn't show up, open Skryver's window and choose "Copy" beside the
take under Recent takes.

Closing the window leaves Skryver running in the tray. To stop it, choose
"Quit Skryver" from its tray icon.

You need 64-bit Windows 10 or 11, a microphone, and the Microsoft Edge WebView2
Runtime, which Windows 11 includes. If the window doesn't open, install it from
https://developer.microsoft.com/microsoft-edge/webview2/

To remove Skryver, quit it and delete this folder. Your settings are in
%APPDATA%\dev.varun.skryver.

Help and source code: https://github.com/varundevarajrvu/skryver
Licences: LICENSE, THIRD_PARTY.md and the licenses folder.
