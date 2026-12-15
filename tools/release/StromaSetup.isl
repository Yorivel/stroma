; StromaSetup.exe's messages beyond Inno Setup's own: VS Code's (build/win32/i18n/messages.en.isl), with Stroma's
; one file type in place of VS Code's editor file types.

[Messages]
FinishedLabel=Setup has finished installing [name] on your computer. The application may be launched by selecting the installed shortcuts.
ConfirmUninstall=Are you sure you want to completely remove %1 and all of its components?

[CustomMessages]
AdditionalIcons=Additional icons:
CreateDesktopIcon=Create a &desktop icon
AssociateWithLibraries=Register %1 to open Stroma libraries (Library.stromalibrary)
RunAfter=Run %1 after installation
Other=Other:
LibraryFile=%1 Library
; (Stroma's own: the Windows integrations of src-tauri/src/shell.rs, first install only; Settings has them later)
NexusLinks=Open Nexus Mods download links with %1
NexusLinksOther=Open Nexus Mods download links with %1 (they open with %2 now)
ArchiveMenu=Add "Install with %1" to the right-click menu of .zip, .7z and .rar archives
