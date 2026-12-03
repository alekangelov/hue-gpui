#ifndef MyAppVersion
  #define MyAppVersion "0.1.0"
#endif

[Setup]
AppId={{8D6E4A2F-5C91-4B3C-9D82-1A6E0F4B9C73}
AppName=Hue Studio
AppVersion={#MyAppVersion}
AppPublisher=Alek Angelov
AppPublisherURL=https://github.com/alekangelov/hue-gpui
AppSupportURL=https://github.com/alekangelov/hue-gpui/issues
DefaultDirName={localappdata}\Programs\Hue Studio
DefaultGroupName=Hue Studio
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\hue-gpui.exe
OutputDir=..\dist
OutputBaseFilename=HueStudio-Setup-x64
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
CloseApplications=force

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "startup"; Description: "Start Hue Studio automatically with Windows"; GroupDescription: "Startup:"; Flags: unchecked

[Files]
Source: "..\target\release\hue-gpui.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\icon.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Hue Studio"; Filename: "{app}\hue-gpui.exe"; IconFilename: "{app}\icon.ico"
Name: "{autodesktop}\Hue Studio"; Filename: "{app}\hue-gpui.exe"; IconFilename: "{app}\icon.ico"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "HueStudio"; ValueData: """{app}\hue-gpui.exe"""; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\hue-gpui.exe"; Description: "{cm:LaunchProgram,Hue Studio}"; Flags: nowait postinstall skipifsilent
