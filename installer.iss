; Makes the installer with Inno Setup. .github/workflows/release.yml calls it:
;   ISCC /DVersion=0.3.0 /DFull installer.iss      Reelcut-Setup.exe
;   ISCC /DVersion=0.3.0 /DFFmpeg=9.1 installer.iss
;                    Reelcut-Update-FFmpeg-9.1.exe, for apps that have that FFmpeg
[Setup]
; Never change this: Windows knows the app by it.
AppId={{8BF9BD1E-A833-4C40-AB07-20CD66249071}
AppName=Reelcut
AppVersion={#Version}
AppPublisher=Dustin Le
AppPublisherURL=https://github.com/dustinle48/reelcut
; Only for this user, so that no administrator is needed, also for updates.
PrivilegesRequired=lowest
DefaultDirName={autopf}\Reelcut
DisableProgramGroupPage=yes
SetupIconFile=assets\reelcut.ico
UninstallDisplayIcon={app}\reelcut.exe
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
; Closing the app would lose an unfinished edit. See PrepareToInstall.
CloseApplications=no
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
OutputDir=target\installer
#ifdef Full
OutputBaseFilename=Reelcut-Setup
#else
OutputBaseFilename=Reelcut-Update-FFmpeg-{#FFmpeg}
#endif

[Files]
Source: "target\release\reelcut.exe"; DestDir: "{app}"; Flags: ignoreversion
#ifdef Full
Source: "ffmpeg\*"; DestDir: "{app}\ffmpeg"; Flags: ignoreversion
#endif

[Icons]
Name: "{autoprograms}\Reelcut"; Filename: "{app}\reelcut.exe"

[Run]
Filename: "{app}\reelcut.exe"; Description: "Start Reelcut"; Flags: nowait postinstall skipifsilent
; After an update.
Filename: "{app}\reelcut.exe"; Flags: nowait skipifnotsilent

[UninstallDelete]
; The app's own settings: the folder for exports and the place of the window.
Type: filesandordirs; Name: "{userappdata}\Reelcut"

[Code]
function IsOpen(Path: String): Boolean;
begin
  Result := False;
  if FileExists(Path) then
    try
      { For writing, which Windows refuses while a program runs. }
      TFileStream.Create(Path, 2).Free;
    except
      Result := True;
    end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  App: String;
  Tries: Integer;
begin
  App := ExpandConstant('{app}\reelcut.exe');
#ifndef Full
  if not FileExists(ExpandConstant('{app}\ffmpeg\ffmpeg.exe')) then
  begin
    Result := 'This only updates Reelcut. To install it, use Reelcut-Setup.exe.';
    Exit;
  end;
#endif
  while IsOpen(App) do
  begin
    Tries := Tries + 1;
    if Tries <= 40 then
      Sleep(250)
    else if MsgBox('Reelcut is still open. Finish what you are doing, close it, and then choose Retry.', mbInformation, MB_RETRYCANCEL) = IDCANCEL then
    begin
      Result := 'Reelcut is still open, so nothing was changed.';
      Exit;
    end;
  end;
end;
