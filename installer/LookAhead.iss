; LookAhead PC sunucusu kurulum paketi (Inno Setup 6).
; Inno Setup 6.3+ gerekir. Derleme: scripts\build-installer.cmd  ->  dist\LookAhead-Setup-<sürüm>.exe

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#define AppName "LookAhead"
#define AppExe "lookahead-server.exe"
#define ReleaseDir "..\target\release"
#define FirewallRule "LookAhead Server"

[Setup]
; Sabit kalmalı: güncellemeler ve kaldırma bu kimlikle eşleşir.
AppId={{8F3A2C1E-6B4D-4E7A-9C2F-1D5E8B7A3F60}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppName}
DefaultDirName={autopf}\{#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\dist
OutputBaseFilename=LookAhead-Setup-{#AppVersion}
SetupIconFile=..\assets\lookahead.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
; Kendi süreçlerimizi PrepareToInstall'da kapatıyoruz; Restart Manager gerçek TrackIR'a dokunmasın.
CloseApplications=no

[Languages]
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[CustomMessages]
turkish.TaskAutostart=Windows açılınca LookAhead'i görev çubuğu tepsisinde başlat
english.TaskAutostart=Start LookAhead in the system tray when Windows starts
french.TaskAutostart=Lancer LookAhead dans la zone de notification au démarrage de Windows
german.TaskAutostart=LookAhead beim Windows-Start im Infobereich starten
spanish.TaskAutostart=Iniciar LookAhead en la bandeja del sistema al arrancar Windows

turkish.TaskHud=HUD telemetri eklentisini Euro Truck Simulator 2 / American Truck Simulator'a kur
english.TaskHud=Install the HUD telemetry plugin into Euro Truck Simulator 2 / American Truck Simulator
french.TaskHud=Installer le plugin de télémétrie HUD dans Euro Truck Simulator 2 / American Truck Simulator
german.TaskHud=HUD-Telemetrie-Plugin in Euro Truck Simulator 2 / American Truck Simulator installieren
spanish.TaskHud=Instalar el plugin de telemetría HUD en Euro Truck Simulator 2 / American Truck Simulator

turkish.GameRunning=Lütfen önce Euro Truck Simulator 2 ve American Truck Simulator'ı kapatın, sonra tekrar deneyin.
english.GameRunning=Please close Euro Truck Simulator 2 and American Truck Simulator first, then try again.
french.GameRunning=Fermez d'abord Euro Truck Simulator 2 et American Truck Simulator, puis réessayez.
german.GameRunning=Bitte schließen Sie zuerst Euro Truck Simulator 2 und American Truck Simulator und versuchen Sie es dann erneut.
spanish.GameRunning=Cierre primero Euro Truck Simulator 2 y American Truck Simulator y vuelva a intentarlo.

turkish.NoGameFound=Steam'de ETS2 veya ATS bulunamadı, HUD eklentisi kurulmadı.%n%nOyun başka bir yerdeyse şu dosyayı oyunun bin\win_x64\plugins klasörüne kopyalayın:%n%1
english.NoGameFound=ETS2 or ATS was not found in Steam, so the HUD plugin was not installed.%n%nIf the game is elsewhere, copy this file into the game's bin\win_x64\plugins folder:%n%1
french.NoGameFound=ETS2 ou ATS est introuvable dans Steam, le plugin HUD n'a donc pas été installé.%n%nSi le jeu est ailleurs, copiez ce fichier dans le dossier bin\win_x64\plugins du jeu :%n%1
german.NoGameFound=ETS2 oder ATS wurde in Steam nicht gefunden, daher wurde das HUD-Plugin nicht installiert.%n%nWenn das Spiel woanders liegt, kopieren Sie diese Datei in den Ordner bin\win_x64\plugins des Spiels:%n%1
spanish.NoGameFound=No se encontró ETS2 ni ATS en Steam, así que el plugin HUD no se instaló.%n%nSi el juego está en otra ubicación, copie este archivo en la carpeta bin\win_x64\plugins del juego:%n%1

turkish.SdkNotice=Oyun her açılışta "SDK eklentisi kullanılıyor" uyarısı gösterecek; Tamam deyin. Bu, HUD eklentisinin yüklendiğini gösterir.
english.SdkNotice=The game will show an "SDK plugin in use" notice on every start; press OK. It means the HUD plugin loaded.
french.SdkNotice=Le jeu affichera à chaque démarrage un avis « plugin SDK utilisé » ; cliquez sur OK. Cela signifie que le plugin HUD est chargé.
german.SdkNotice=Das Spiel zeigt bei jedem Start einen Hinweis „SDK-Plugin wird verwendet“; klicken Sie auf OK. Das bedeutet, dass das HUD-Plugin geladen wurde.
spanish.SdkNotice=El juego mostrará en cada inicio un aviso de «plugin SDK en uso»; pulse Aceptar. Significa que el plugin HUD se ha cargado.

turkish.LaunchApp=LookAhead'i şimdi başlat
english.LaunchApp=Start LookAhead now
french.LaunchApp=Lancer LookAhead maintenant
german.LaunchApp=LookAhead jetzt starten
spanish.LaunchApp=Iniciar LookAhead ahora

[Tasks]
Name: "autostart"; Description: "{cm:TaskAutostart}"
Name: "hudplugin"; Description: "{cm:TaskHud}"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\THIRD-PARTY-LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#ReleaseDir}\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#ReleaseDir}\NPClient64.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#ReleaseDir}\TrackIR.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#ReleaseDir}\lookahead_telemetry.dll"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Registry]
; Uygulamanın kendi "Windows ile başlat" anahtarıyla aynı değer.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "LookAhead"; ValueData: """{app}\{#AppExe}"" --tray"; Tasks: autostart

[Run]
; Telefon UDP/TCP 4242'ye bağlanır. Ev Wi-Fi'ı çoğu zaman "Ortak" ağ olarak kayıtlı olduğu için profile=any.
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""{#FirewallRule}"""; Flags: runhidden waituntilterminated
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""{#FirewallRule}"" dir=in action=allow program=""{app}\{#AppExe}"" protocol=UDP localport=4242 profile=any"; Flags: runhidden waituntilterminated
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""{#FirewallRule}"" dir=in action=allow program=""{app}\{#AppExe}"" protocol=TCP localport=4242 profile=any"; Flags: runhidden waituntilterminated
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchApp}"; Flags: nowait postinstall skipifsilent runasoriginaluser

[UninstallRun]
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""{#FirewallRule}"""; Flags: runhidden waituntilterminated; RunOnceId: "DeleteFirewallRule"

[UninstallDelete]
Type: files; Name: "{app}\plugins.txt"

[Code]
const
  NPKey = 'Software\NaturalPoint\NATURALPOINT\NPClient Location';
  BackupKey = 'Software\LookAhead';
  BackupValue = 'PreviousNPClientPath';
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  PluginFile = 'lookahead_telemetry.dll';

function IsProcessRunning(ExeName: String): Boolean;
var
  ResultCode: Integer;
begin
  Result := Exec(ExpandConstant('{cmd}'),
    '/C tasklist /FI "IMAGENAME eq ' + ExeName + '" /NH | find /I "' + ExeName + '" >NUL',
    '', SW_HIDE, ewWaitUntilTerminated, ResultCode) and (ResultCode = 0);
end;

function GameRunning: Boolean;
begin
  Result := IsProcessRunning('eurotrucks2.exe') or IsProcessRunning('amtrucks.exe');
end;

{ Stops the server (any install location) and only our dummy TrackIR.exe, never a real TrackIR. }
procedure StopOurProcesses;
var
  ResultCode: Integer;
begin
  Exec('powershell.exe',
    '-NoProfile -ExecutionPolicy Bypass -Command "' +
    'Get-Process lookahead-server -ErrorAction SilentlyContinue | Stop-Process -Force; ' +
    'Get-Process TrackIR -ErrorAction SilentlyContinue | ' +
    'Where-Object { $_.Path -and $_.Path -like ''*\LookAhead\TrackIR.exe'' } | Stop-Process -Force"',
    '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

procedure AddLibrary(var Libs: TArrayOfString; Path: String);
var
  i: Integer;
begin
  StringChangeEx(Path, '/', '\', True);
  Path := RemoveBackslash(Path);
  if Path = '' then exit;
  for i := 0 to GetArrayLength(Libs) - 1 do
    if CompareText(Libs[i], Path) = 0 then exit;
  SetArrayLength(Libs, GetArrayLength(Libs) + 1);
  Libs[GetArrayLength(Libs) - 1] := Path;
end;

{ Steam's own folder plus every library listed in steamapps\libraryfolders.vdf. }
function SteamLibraries: TArrayOfString;
var
  SteamPath, Line, Value: String;
  Lines, Libs: TArrayOfString;
  i: Integer;
begin
  SetArrayLength(Libs, 0);
  if RegQueryStringValue(HKCU, 'Software\Valve\Steam', 'SteamPath', SteamPath) or
     RegQueryStringValue(HKLM, 'SOFTWARE\WOW6432Node\Valve\Steam', 'InstallPath', SteamPath) then
  begin
    AddLibrary(Libs, SteamPath);
    if LoadStringsFromFile(AddBackslash(SteamPath) + 'steamapps\libraryfolders.vdf', Lines) then
      for i := 0 to GetArrayLength(Lines) - 1 do
      begin
        Line := Trim(Lines[i]);
        if Pos('"path"', Line) = 1 then
        begin
          Value := Trim(Copy(Line, 7, Length(Line)));
          if (Length(Value) >= 2) and (Value[1] = '"') and (Value[Length(Value)] = '"') then
          begin
            Value := Copy(Value, 2, Length(Value) - 2);
            StringChangeEx(Value, '\\', '\', True);
            AddLibrary(Libs, Value);
          end;
        end;
      end;
  end;
  Result := Libs;
end;

{ Copies the plugin into each found game and records the copies for the uninstaller. }
procedure InstallHudPlugin;
var
  Libs, Copied: TArrayOfString;
  Games: array[0..1] of String;
  i, g: Integer;
  GameDir, PluginDir: String;
begin
  Games[0] := 'Euro Truck Simulator 2';
  Games[1] := 'American Truck Simulator';
  Libs := SteamLibraries;
  SetArrayLength(Copied, 0);
  for i := 0 to GetArrayLength(Libs) - 1 do
    for g := 0 to 1 do
    begin
      GameDir := Libs[i] + '\steamapps\common\' + Games[g];
      if DirExists(GameDir + '\bin\win_x64') then
      begin
        PluginDir := GameDir + '\bin\win_x64\plugins';
        ForceDirectories(PluginDir);
        if FileCopy(ExpandConstant('{app}\') + PluginFile, PluginDir + '\' + PluginFile, False) then
        begin
          SetArrayLength(Copied, GetArrayLength(Copied) + 1);
          Copied[GetArrayLength(Copied) - 1] := PluginDir + '\' + PluginFile;
          Log('HUD eklentisi kuruldu: ' + PluginDir);
        end else
          Log('HUD eklentisi kopyalanamadı: ' + PluginDir);
      end;
    end;
  SaveStringsToFile(ExpandConstant('{app}\plugins.txt'), Copied, False);
  if not WizardSilent then
  begin
    if GetArrayLength(Copied) = 0 then
      MsgBox(FmtMessage(CustomMessage('NoGameFound'), [ExpandConstant('{app}\') + PluginFile]), mbInformation, MB_OK)
    else
      MsgBox(CustomMessage('SdkNotice'), mbInformation, MB_OK);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  { The game keeps NPClient64.dll and the plugin locked while running. }
  if GameRunning then
  begin
    Result := CustomMessage('GameRunning');
    exit;
  end;
  StopOurProcesses;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('hudplugin') then
    InstallHudPlugin;
end;

function InitializeUninstall: Boolean;
begin
  Result := True;
  while GameRunning do
  begin
    if MsgBox(CustomMessage('GameRunning'), mbError, MB_RETRYCANCEL) = IDCANCEL then
    begin
      Result := False;
      exit;
    end;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Lines: TArrayOfString;
  i: Integer;
  Current, Previous: String;
begin
  if CurUninstallStep <> usUninstall then exit;
  StopOurProcesses;

  if LoadStringsFromFile(ExpandConstant('{app}\plugins.txt'), Lines) then
    for i := 0 to GetArrayLength(Lines) - 1 do
      if Lines[i] <> '' then
        DeleteFile(Lines[i]);

  { Set by the installer task or by the app's own "Windows ile başlat" switch. }
  RegDeleteValue(HKCU, RunKey, 'LookAhead');

  { Give the TrackIR redirect back to whoever had it before (e.g. opentrack). }
  if RegQueryStringValue(HKCU, NPKey, 'Path', Current) and
     (CompareText(RemoveBackslash(Current), RemoveBackslash(ExpandConstant('{app}'))) = 0) then
  begin
    if RegQueryStringValue(HKCU, BackupKey, BackupValue, Previous) and (Previous <> '') then
      RegWriteStringValue(HKCU, NPKey, 'Path', Previous)
    else
      RegDeleteValue(HKCU, NPKey, 'Path');
  end;
  RegDeleteKeyIncludingSubkeys(HKCU, BackupKey);
end;
