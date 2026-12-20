; LocalSound Windows Release Installer Script (Inno Setup 6)
; Adapted from LocalSend's Inno Setup workflow for localsound_app.exe

#ifndef MyAppVersion
  #define MyAppVersion "0.1.0"
#endif

#ifndef ReleaseDir
  #define ReleaseDir "..\..\..\app\build\windows\x64\runner\Release"
#endif

#ifndef OutputDir
  #define OutputDir "..\..\..\dist\windows"
#endif

[Setup]
AppId={{8F64B3A2-6D1C-4C19-9E73-4F2B9A1C5331}
AppName=LocalSound
AppVersion={#MyAppVersion}
AppPublisher=LocalSound
DefaultDirName={autopf}\LocalSound
DefaultGroupName=LocalSound
AllowNoIcons=yes
LicenseFile=..\..\..\Cargo.toml
OutputDir={#OutputDir}
OutputBaseFilename=LocalSound-Setup-{#MyAppVersion}-x64
SetupIconFile=..\..\..\app\windows\runner\resources\app_icon.ico
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "firewallrule"; Description: "Allow LocalSound LAN audio & discovery (TCP/UDP port 53317) in Windows Firewall (requires admin install)"; GroupDescription: "Networking:"

[Files]
Source: "{#ReleaseDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\LocalSound"; Filename: "{app}\localsound_app.exe"; IconFilename: "{app}\localsound_app.exe"
Name: "{group}\{cm:UninstallProgram,LocalSound}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\LocalSound"; Filename: "{app}\localsound_app.exe"; IconFilename: "{app}\localsound_app.exe"; Tasks: desktopicon

[Run]
Filename: "netsh.exe"; Parameters: "advfirewall firewall add rule name=""LocalSound LAN Control (TCP 53317)"" dir=in action=allow program=""{app}\localsound_app.exe"" protocol=TCP localport=53317 profile=private"; Flags: runhidden; Tasks: firewallrule; Check: IsAdminInstallMode
Filename: "netsh.exe"; Parameters: "advfirewall firewall add rule name=""LocalSound LAN Audio & Discovery (UDP 53317)"" dir=in action=allow program=""{app}\localsound_app.exe"" protocol=UDP localport=53317 profile=private"; Flags: runhidden; Tasks: firewallrule; Check: IsAdminInstallMode
Filename: "{app}\localsound_app.exe"; Description: "{cm:LaunchProgram,LocalSound}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "netsh.exe"; Parameters: "advfirewall firewall delete rule name=""LocalSound LAN Control (TCP 53317)"""; Flags: runhidden; RunOnceId: "DelLocalSoundTcpFirewall"; Check: IsAdminInstallMode
Filename: "netsh.exe"; Parameters: "advfirewall firewall delete rule name=""LocalSound LAN Audio & Discovery (UDP 53317)"""; Flags: runhidden; RunOnceId: "DelLocalSoundUdpFirewall"; Check: IsAdminInstallMode
