# Code signing policy

**Meltem isn't signed yet**, so Windows warns about an unknown publisher when you open the installer. Once releases are
signed, this page will say who provides the certificate.

## Check your download

Only download Meltem from its [releases page](../../../releases). Every release lists the SHA-256 of its installer, a number
that changes if anything in the file does. To compare it, run this where the installer is:

```powershell
Get-FileHash .\Meltem_*_x64-setup.exe
```

This shows that you have the same file as on the releases page. It doesn't tell you who made it. That's what a signature is for.

## Who does what

- **Author, reviewer and approver:** [Wallbitt](https://github.com/Wallbitt). Changes from anybody else are reviewed before they go in.
- Every release is approved by hand.
- Only installers built from the code in this repository are released, with the
  [steps written down here](releasing.md). The parts it's built from are pinned in `Cargo.lock` and listed in
  [THIRD-PARTY.txt](../THIRD-PARTY.txt).

## Privacy

Meltem never sends anything about your files or your PC. [What leaves your PC](../README.md#what-leaves-your-pc) has the details.

If Windows' own web view (WebView2) is missing, the installer downloads it from Microsoft, and
[Microsoft's privacy statement](https://privacy.microsoft.com/privacystatement) applies to it.

## Removing it

Open Windows' settings, Apps, Installed apps, and uninstall Meltem there. The uninstaller asks whether its own data should go too. Games
that were made smaller or moved stay as they are and keep working.

## Something looks wrong?

If a file claims to be Meltem but doesn't match, or you find a security problem, please
[open an issue](../../../issues). Leave out anything private.
