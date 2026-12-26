; StromaSetup.exe: Stroma's installer, VS Code's User Setup copied (github.com/microsoft/vscode,
; build/win32/code.iss, with InstallTarget "user"): Inno Setup's modern wizard, installed for the current user into
; %LOCALAPPDATA%\Programs\Stroma without admin rights, a Start Menu folder, the desktop icon as an unticked task,
; Stroma's library files registered, Stroma launched at the end. Stroma's own tasks, on a first install only (later
; the Settings page has them, so an update never undoes a choice made there): Nexus Mods' links and "Install with
; Stroma" on archives, which Stroma.exe writes itself (--shell, src-tauri/src/shell.rs), as the uninstaller takes them
; away again (the links back to the program that had them). Built by tools/release/release.py with Inno Setup 6
; (ISCC.exe), which passes:
;   /DVersion=0.2.0  /DSourceExe=<Stroma.exe>  /DOutputDir=<dist\0.2.0>  /DImagesDir=<the wizard images>
;   /DIconFile=<icon.ico>
; Its messages beyond Inno's own are VS Code's (build/win32/i18n/messages.en.isl), in StromaSetup.isl.

#define NameLong "Stroma"
#define ExeBasename "Stroma"
; (one id for every version: Windows' Apps list and updates find the install by it; never change it)
#define AppId "{{8AC39090-0BE8-46F7-99E9-1DD78E75FC8B}"
; (Stroma holds this mutex while it runs, as VS Code holds "vscodeuser": setup asks to close it first)
#define AppMutex "StromaUser"
#define RegValueName "Stroma"
#define LibraryExtension ".stromalibrary"

[Setup]
AppId={#AppId}
AppName={#NameLong}
AppVerName={#NameLong} {#Version}
AppPublisher=Yorivel
AppPublisherURL=https://github.com/Yorivel/stroma
AppSupportURL=https://github.com/Yorivel/stroma/issues
AppUpdatesURL=https://github.com/Yorivel/stroma/releases
DefaultGroupName={#NameLong}
AllowNoIcons=yes
OutputDir={#OutputDir}
OutputBaseFilename=StromaSetup
Compression=lzma
SolidCompression=yes
AppMutex={#AppMutex}
SetupMutex={#AppMutex}setup
WizardImageFile={#ImagesDir}\inno-big-100.bmp,{#ImagesDir}\inno-big-125.bmp,{#ImagesDir}\inno-big-150.bmp,{#ImagesDir}\inno-big-175.bmp,{#ImagesDir}\inno-big-200.bmp,{#ImagesDir}\inno-big-225.bmp,{#ImagesDir}\inno-big-250.bmp
WizardSmallImageFile={#ImagesDir}\inno-small-100.bmp,{#ImagesDir}\inno-small-125.bmp,{#ImagesDir}\inno-small-150.bmp,{#ImagesDir}\inno-small-175.bmp,{#ImagesDir}\inno-small-200.bmp,{#ImagesDir}\inno-small-225.bmp,{#ImagesDir}\inno-small-250.bmp
SetupIconFile={#IconFile}
UninstallDisplayIcon={app}\{#ExeBasename}.exe
ChangesAssociations=true
MinVersion=10.0
AppVersion={#Version}
VersionInfoVersion={#Version}
ShowLanguageDialog=auto
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
; (VS Code: updates signal Stroma to close, so force is safe; for a user running setup by hand Stroma asks first)
CloseApplications=force
DefaultDirName={userpf}\{#NameLong}
PrivilegesRequired=lowest

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl,StromaSetup.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "associatewithfiles"; Description: "{cm:AssociateWithLibraries,{#NameLong}}"; GroupDescription: "{cm:Other}"
Name: "nexuslinks"; Description: "{cm:NexusLinks,{#NameLong}}"; GroupDescription: "{cm:Other}"; Check: IsFirstInstall
Name: "archivemenu"; Description: "{cm:ArchiveMenu,{#NameLong}}"; GroupDescription: "{cm:Other}"; Check: IsFirstInstall
Name: "runcode"; Description: "{cm:RunAfter,{#NameLong}}"; GroupDescription: "{cm:Other}"; Check: WizardSilent

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "{#ExeBasename}.exe"; Flags: ignoreversion

[UninstallDelete]
; What an update in progress leaves beside the exe (update.rs), if Stroma never started again to remove it.
Type: files; Name: "{app}\{#ExeBasename}.old.exe"
Type: files; Name: "{app}\{#ExeBasename}.new.exe"

[Icons]
Name: "{group}\{#NameLong}"; Filename: "{app}\{#ExeBasename}.exe"
Name: "{autodesktop}\{#NameLong}"; Filename: "{app}\{#ExeBasename}.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\{#ExeBasename}.exe"; Description: "{cm:LaunchProgram,{#NameLong}}"; Tasks: runcode; Flags: nowait postinstall; Check: WizardSilent
Filename: "{app}\{#ExeBasename}.exe"; Description: "{cm:LaunchProgram,{#NameLong}}"; Flags: nowait postinstall; Check: WizardNotSilent

[Registry]
; A library's marker (Library.stromalibrary) opens with Stroma, which adds the library (VS Code's associatewithfiles,
; for Stroma's one file type). The extension is only ever Stroma's, so uninstalling removes its whole key.
Root: HKCU; Subkey: "Software\Classes\{#LibraryExtension}"; ValueType: string; ValueName: ""; ValueData: "{#RegValueName}{#LibraryExtension}"; Flags: uninsdeletekey; Tasks: associatewithfiles
Root: HKCU; Subkey: "Software\Classes\{#LibraryExtension}\OpenWithProgids"; ValueType: string; ValueName: "{#RegValueName}{#LibraryExtension}"; ValueData: ""; Flags: uninsdeletekey; Tasks: associatewithfiles
Root: HKCU; Subkey: "Software\Classes\{#RegValueName}{#LibraryExtension}"; ValueType: string; ValueName: ""; ValueData: "{cm:LibraryFile,{#NameLong}}"; Flags: uninsdeletekey; Tasks: associatewithfiles
Root: HKCU; Subkey: "Software\Classes\{#RegValueName}{#LibraryExtension}\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\{#ExeBasename}.exe"",0"; Tasks: associatewithfiles
Root: HKCU; Subkey: "Software\Classes\{#RegValueName}{#LibraryExtension}\shell\open"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#ExeBasename}.exe"""; Tasks: associatewithfiles
Root: HKCU; Subkey: "Software\Classes\{#RegValueName}{#LibraryExtension}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#ExeBasename}.exe"" ""%1"""; Tasks: associatewithfiles

[Code]
var
  FirstInstall: Boolean;
  TasksShown: Boolean;

function InitializeSetup(): Boolean;
begin
  Result := True;
  FirstInstall := not RegKeyExists(HKCU, ExpandConstant('Software\Microsoft\Windows\CurrentVersion\Uninstall\{#AppId}_is1'));
  if not WizardSilent() and IsAdmin() then begin
    if MsgBox('This User Installer is not meant to be run as an Administrator. Stroma is installed for one user at a time. Are you sure you want to continue?', mbError, MB_OKCANCEL) = IDCANCEL then begin
      Result := False;
    end;
  end;
end;

function IsFirstInstall(): Boolean;
begin
  Result := FirstInstall;
end;

// The program Nexus Mods' links open with now (its file name; '' for none or Stroma): Windows' merged view of the
// user's and the machine's nxm key, as shell.rs reads it.
function OtherLinksProgram(): String;
var
  Command, Exe: String;
begin
  Result := '';
  if not RegQueryStringValue(HKCR, 'nxm\shell\open\command', '', Command) then exit;
  Command := Trim(Command);
  if Copy(Command, 1, 1) = '"' then begin
    Delete(Command, 1, 1);
    Exe := Copy(Command, 1, Pos('"', Command) - 1);
  end else if Pos(' ', Command) > 0 then
    Exe := Copy(Command, 1, Pos(' ', Command) - 1)
  else
    Exe := Command;
  if (Exe <> '') and (CompareText(Exe, ExpandConstant('{app}\{#ExeBasename}.exe')) <> 0) then
    Result := ExtractFileName(Exe);
end;

// Another program has the links: the task names it and starts unticked (Stroma asks before taking them, #46).
procedure CurPageChanged(CurPageID: Integer);
var
  Other, Caption: String;
  I: Integer;
begin
  if (CurPageID <> wpSelectTasks) or TasksShown then exit;
  TasksShown := True;
  // (a silent install's own /TASKS= list is what it asked for)
  if WizardSilent() and (ExpandConstant('{param:TASKS|}') <> '') then exit;
  Other := OtherLinksProgram();
  if Other = '' then exit;
  Caption := ExpandConstant('{cm:NexusLinks,{#NameLong}}');
  for I := 0 to WizardForm.TasksList.Items.Count - 1 do
    if WizardForm.TasksList.ItemCaption[I] = Caption then begin
      WizardForm.TasksList.ItemCaption[I] := FmtMessage(CustomMessage('NexusLinksOther'), ['{#NameLong}', Other]);
      WizardForm.TasksList.Checked[I] := False;
    end;
end;

// Installed: Stroma.exe writes what the tasks chose (shell.rs).
procedure CurStepChanged(CurStep: TSetupStep);
var
  Args: String;
  ResultCode: Integer;
begin
  if CurStep <> ssPostInstall then exit;
  Args := '';
  if WizardIsTaskSelected('nexuslinks') then Args := Args + ' links';
  if WizardIsTaskSelected('archivemenu') then Args := Args + ' archives';
  if Args <> '' then
    Exec(ExpandConstant('{app}\{#ExeBasename}.exe'), '--shell' + Args, '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

function WizardNotSilent(): Boolean;
begin
  Result := not WizardSilent();
end;

// After "Are you sure you want to completely remove Stroma?", before the program goes: Stroma asks whether to remove
// its data too (settings and sign-in, libraries; src-tauri/src/uninstall.rs). VS Code's uninstaller keeps its user
// data and asks nothing; Stroma keeps everything by default too. A silent uninstall (an update, a script) asks nothing.
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ResultCode: Integer;
begin
  if CurUninstallStep <> usUninstall then exit;
  // (first, as Cancel there stops the uninstall with nothing removed: uninstall.rs CANCELLED)
  if not UninstallSilent() then
    if Exec(ExpandConstant('{app}\{#ExeBasename}.exe'), '--uninstall', '', SW_SHOW, ewWaitUntilTerminated, ResultCode) then
      if ResultCode = 10 then
        Abort;
  // (always, silent too: the links go back to the program that had them, the archive menu goes)
  Exec(ExpandConstant('{app}\{#ExeBasename}.exe'), '--shell off', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;
