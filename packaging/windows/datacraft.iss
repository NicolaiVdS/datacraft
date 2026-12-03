; DataCraft per-user Windows installer (phase 123, item M146).
;
; Signed? No - the project ships unsigned artifacts until a certificate
; budget exists (M148); SmartScreen warns on first run either way, so the
; installer adds convenience (Start Menu, Apps & Features, clean uninstall),
; not a new trust claim.
;
; Deliberately NO file associations: the desktop binary reads no arguments
; today, so registering .mdb/.accdb would promise what the app cannot keep.
;
; Build (from the repository root, after `cargo build --release`):
;   iscc /DMyAppVersion=<version> packaging\windows\datacraft.iss
; Output: dist/datacraft-<version>-setup.exe

#ifndef MyAppVersion
  #define MyAppVersion "0.0.0"
#endif

[Setup]
; Fixed identity: upgrades and the uninstall entry must resolve to the same
; product across versions. The doubled brace is Inno's escape for a literal.
AppId={{7E2C3B5A-9B1D-4F0E-8C3A-2D6F1A4B7C90}
AppName=DataCraft
AppVersion={#MyAppVersion}
AppVerName=DataCraft {#MyAppVersion}
AppPublisher=RealRauch
AppPublisherURL=https://github.com/RealRauch/datacraft
AppSupportURL=https://github.com/RealRauch/datacraft/issues
AppUpdatesURL=https://github.com/RealRauch/datacraft/releases
; Apps & Features shows the bare product name; the version sits beside it.
UninstallDisplayName=DataCraft
DefaultDirName={userappdata}\Programs\DataCraft
DefaultGroupName=DataCraft
DisableProgramGroupPage=yes
; Per-user, no UAC: the Access audience installs without an administrator.
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
OutputDir=..\..\dist
OutputBaseFilename=datacraft-{#MyAppVersion}-setup
SetupIconFile=..\..\assets\app-icon\datacraft.ico
UninstallDisplayIcon={app}\datacraft.exe
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; The binaries and notices are shipped unmodified; keep the file dates.
TouchDate=none
TouchTime=none

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "addtopath"; Description: "Add the DataCraft CLI and MCP endpoint to the user PATH"; GroupDescription: "Command line:"; Flags: unchecked

[Files]
Source: "..\..\target\release\datacraft.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\target\release\datacraft-cli.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\target\release\datacraft-mcp.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\samples\*"; DestDir: "{app}\samples"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\..\THIRD-PARTY-NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\DataCraft"; Filename: "{app}\datacraft.exe"
Name: "{userdesktop}\DataCraft"; Filename: "{app}\datacraft.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\datacraft.exe"; Description: "Launch DataCraft"; Flags: nowait postinstall skipifsilent

[Code]
const
  EnvironmentKey = 'Environment';

procedure AddToUserPath(const Entry: string);
var
  Paths: string;
begin
  if not RegQueryStringValue(HKEY_CURRENT_USER, EnvironmentKey, 'Path', Paths) then
    Paths := '';
  if Pos(';' + Uppercase(Entry) + ';', ';' + Uppercase(Paths) + ';') > 0 then
    Exit;
  if (Paths <> '') and (Paths[Length(Paths)] <> ';') then
    Paths := Paths + ';';
  RegWriteExpandStringValue(HKEY_CURRENT_USER, EnvironmentKey, 'Path', Paths + Entry);
end;

procedure RemoveFromUserPath(const Entry: string);
var
  Paths, Part, Remaining: string;
  Separator: Integer;
  Changed: Boolean;
begin
  if not RegQueryStringValue(HKEY_CURRENT_USER, EnvironmentKey, 'Path', Paths) then
    Exit;
  Remaining := '';
  Changed := False;
  while Paths <> '' do
  begin
    Separator := Pos(';', Paths);
    if Separator = 0 then
    begin
      Part := Paths;
      Paths := '';
    end
    else
    begin
      Part := Copy(Paths, 1, Separator - 1);
      Delete(Paths, 1, Separator);
    end;
    if CompareText(Part, Entry) = 0 then
      Changed := True
    else if Part <> '' then
    begin
      if Remaining <> '' then
        Remaining := Remaining + ';';
      Remaining := Remaining + Part;
    end;
  end;
  if Changed then
    RegWriteExpandStringValue(HKEY_CURRENT_USER, EnvironmentKey, 'Path', Remaining);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('addtopath') then
    AddToUserPath(ExpandConstant('{app}'));
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RemoveFromUserPath(ExpandConstant('{app}'));
end;
