#ifndef MyAppVersion
  #define MyAppVersion "0.2.56"
#endif
#ifndef MyAppTag
  #define MyAppTag "v0.2.56"
#endif

[Setup]
AppId={{8F3B9A2C-4E1D-4C6A-9B7E-2D5F1A8C3E90}
AppName=Gonavo
AppVersion={#MyAppVersion}
AppVerName=Gonavo {#MyAppVersion}
AppPublisher=Hoàng Việt Quang
AppCopyright=Copyright (C) 2026 Hoàng Việt Quang (qivarnq3g)
AppPublisherURL=https://github.com/qivarnq3g/gonavo
AppSupportURL=https://github.com/qivarnq3g/gonavo/issues
AppUpdatesURL=https://github.com/qivarnq3g/gonavo/releases
DefaultDirName={autopf}\Gonavo
DefaultGroupName=Gonavo
DisableProgramGroupPage=yes
LicenseFile=..\LICENSE
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=Gonavo-Setup-{#MyAppTag}-x64
SetupIconFile=gonavo.ico
UninstallDisplayIcon={app}\gonavo-launcher.exe
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
WizardImageFile=images\wizard-large-164.png,images\wizard-large-246.png,images\wizard-large-328.png,images\wizard-large-410.png
WizardSmallImageFile=images\wizard-small-55.png,images\wizard-small-83.png,images\wizard-small-110.png,images\wizard-small-138.png
CloseApplications=yes
ChangesEnvironment=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "startup"; Description: "Launch Gonavo automatically when signing in to Windows"; GroupDescription: "Additional options:"

[InstallDelete]
Type: files; Name: "{userprograms}\Gonavo.lnk"

[Files]
Source: "..\target\release\gonavo.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\gonavo-launcher.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "gonavo.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Gonavo"; Filename: "{app}\gonavo-launcher.exe"; IconFilename: "{app}\gonavo-launcher.exe"; Comment: "Instant Windows file and app launcher"

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Gonavo"; ValueData: """{app}\gonavo-launcher.exe"" --background"; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\gonavo.exe"; Parameters: "install --service-only"; StatusMsg: "Starting the Gonavo file indexing service..."; Flags: runhidden waituntilterminated
Filename: "{app}\gonavo.exe"; Parameters: "disable {code:PrivacyDisables}"; StatusMsg: "Applying your privacy choices..."; Flags: runhidden waituntilterminated runasoriginaluser; Check: HasPrivacyDisables
Filename: "{app}\gonavo-launcher.exe"; Description: "Launch Gonavo"; Flags: nowait postinstall skipifsilent runasoriginaluser
Filename: "{app}\gonavo-launcher.exe"; Flags: nowait skipifnotsilent runasoriginaluser

[UninstallRun]
Filename: "{app}\gonavo.exe"; Parameters: "uninstall --service-only"; Flags: runhidden waituntilterminated; RunOnceId: "RemoveGonavoService"

[UninstallDelete]
Type: files; Name: "{userprograms}\Gonavo.lnk"

[Code]
const
  ServiceName = 'Gonavo';
  LauncherImage = 'gonavo-launcher.exe';
  PortableImage = 'Gonavo.exe';
  CloseAttempts = 40;

var
  PrivacyPage: TOutputMsgMemoWizardPage;
  NoWebSuggestions: TNewCheckBox;
  NoUpdateCheck: TNewCheckBox;
  ServiceStopped: Boolean;
  LauncherClosed: Boolean;
  InstallSucceeded: Boolean;

function PrivacyNotice: String;
begin
  Result :=
    'Gonavo has no accounts, telemetry, analytics or crash reporting. Your file index, search history, learned choices and settings stay on your PC.' + #13#10#13#10 +
    'Gonavo connects to the internet only in these cases:' + #13#10#13#10 +
    'Web search suggestions (on by default)' + #13#10 +
    'After a short pause in typing, the text of a plain search is sent to Google''s suggestion service (suggestqueries.google.com). Calculations, paths, extension filters, in: searches, dictionary lookups and site keywords are never sent.' + #13#10#13#10 +
    'Dictionary & Translate (on by default)' + #13#10 +
    'Only when you type a dictionary prefix (dict, td, tr, define, ev, ve, en, vi) and no offline StarDict match is found in the dictionaries folder, the word or phrase is sent to translate.googleapis.com.' + #13#10#13#10 +
    'Update checks (on by default)' + #13#10 +
    'Once a day, and when you click Check for Updates, Gonavo asks the GitHub API (api.github.com) for the latest release.' + #13#10#13#10 +
    'Actions you choose' + #13#10 +
    'Opening a web result passes its address to your default browser. Installing an update downloads it from GitHub Releases.' + #13#10#13#10 +
    'You can change these settings at any time in Gonavo Settings. Full privacy policy: https://github.com/qivarnq3g/gonavo#privacy';
end;

function CreatePrivacyCheckBox(const Caption: String; Top: Integer): TNewCheckBox;
begin
  Result := TNewCheckBox.Create(PrivacyPage);
  Result.Parent := PrivacyPage.Surface;
  Result.Caption := Caption;
  Result.Left := 0;
  Result.Top := Top;
  Result.Width := PrivacyPage.SurfaceWidth;
  Result.Height := ScaleY(17);
  Result.Anchors := [akLeft, akRight, akBottom];
end;

procedure InitializeWizard;
begin
  PrivacyPage := CreateOutputMsgMemoPage(wpSelectTasks, 'Privacy',
    'Please read how Gonavo uses the internet.',
    'Web search suggestions and update checks are on by default. To turn either off for your Windows account, tick its box below. A clear box keeps the current setting.',
    PrivacyNotice);
  NoUpdateCheck := CreatePrivacyCheckBox('Turn off automatic update checks', PrivacyPage.SurfaceHeight - ScaleY(17));
  NoWebSuggestions := CreatePrivacyCheckBox('Turn off web search suggestions', NoUpdateCheck.Top - ScaleY(24));
  PrivacyPage.RichEditViewer.Height := NoWebSuggestions.Top - ScaleY(12) - PrivacyPage.RichEditViewer.Top;
end;

function PrivacyDisables(Param: String): String;
begin
  Result := '';
  if NoWebSuggestions.Checked then
    Result := Result + ' web-suggestions';
  if NoUpdateCheck.Checked then
    Result := Result + ' update-check';
  Result := Trim(Result);
end;

function HasPrivacyDisables: Boolean;
begin
  Result := PrivacyDisables('') <> '';
end;

procedure AddMemoSection(var Memo: String; const Section, NewLine: String);
begin
  if Section <> '' then
  begin
    if Memo <> '' then
      Memo := Memo + NewLine + NewLine;
    Memo := Memo + Section;
  end;
end;

function UpdateReadyMemo(Space, NewLine, MemoUserInfoInfo, MemoDirInfo, MemoTypeInfo, MemoComponentsInfo, MemoGroupInfo, MemoTasksInfo: String): String;
var
  Privacy: String;
begin
  Result := '';
  AddMemoSection(Result, MemoUserInfoInfo, NewLine);
  AddMemoSection(Result, MemoDirInfo, NewLine);
  AddMemoSection(Result, MemoTypeInfo, NewLine);
  AddMemoSection(Result, MemoComponentsInfo, NewLine);
  AddMemoSection(Result, MemoGroupInfo, NewLine);
  AddMemoSection(Result, MemoTasksInfo, NewLine);
  Privacy := '';
  if NoWebSuggestions.Checked then
    Privacy := Privacy + NewLine + Space + NoWebSuggestions.Caption;
  if NoUpdateCheck.Checked then
    Privacy := Privacy + NewLine + Space + NoUpdateCheck.Caption;
  if Privacy <> '' then
    AddMemoSection(Result, 'Privacy:' + Privacy, NewLine);
end;

function CloseEveryProcess(const ImageName: String): Boolean;
var
  Attempt: Integer;
  ResultCode: Integer;
begin
  Result := False;
  for Attempt := 1 to CloseAttempts do
  begin
    if not Exec('taskkill.exe', '/F /IM ' + ImageName, '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
      Exit;
    if ResultCode = 128 then
    begin
      Log(Format('No %s left after %d checks', [ImageName, Attempt]));
      Exit;
    end;
    Result := True;
    Sleep(250);
  end;
  Log(Format('%s is still running after %d checks', [ImageName, CloseAttempts]));
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode: Integer;
begin
  if Exec('net.exe', 'stop ' + ServiceName + ' /y', '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
    ServiceStopped := ResultCode = 0;
  LauncherClosed := CloseEveryProcess(LauncherImage);
  Exec('taskkill.exe', '/F /IM ' + PortableImage, '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(500);
  Result := '';
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssDone then
    InstallSucceeded := True;
end;

procedure DeinitializeSetup;
var
  ResultCode: Integer;
  Launcher: String;
begin
  if InstallSucceeded then
    Exit;
  if ServiceStopped then
    Exec('sc.exe', 'start ' + ServiceName, '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  if LauncherClosed then
  begin
    Launcher := ExpandConstant('{app}\' + LauncherImage);
    if FileExists(Launcher) then
    try
      ExecAsOriginalUser(Launcher, '', '', SW_SHOWNORMAL, ewNoWait, ResultCode);
    except
      Log('Could not reopen Gonavo: ' + GetExceptionMessage);
    end;
  end;
end;
