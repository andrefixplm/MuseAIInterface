#define Product "MUSE AI Interface"
#define Exe "muse_nexus.exe"
#ifndef Version
  #error Informe /DVersion
#endif
#define Bundle "dist\MUSE-AI-Interface-" + Version + "-Portable"
[Setup]
AppId={{A84B2AB7-7AA6-40EE-AE77-FD143DE689CE}
AppName={#Product}
AppVersion={#Version}
AppPublisher=Andreunix
VersionInfoVersion={#Version}.0
VersionInfoDescription=MUSE AI Interface com NEXO e BESTMIND Mini
DefaultDirName={localappdata}\Programs\MUSE AI Interface
DefaultGroupName={#Product}
DisableProgramGroupPage=yes
AllowNoIcons=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayIcon={app}\{#Exe}
SetupIconFile=assets\nexo.ico
WizardStyle=modern
OutputDir=dist
OutputBaseFilename=MUSE-AI-Interface-{#Version}-Setup-x64
Compression=lzma2
SolidCompression=yes
CloseApplications=no
RestartApplications=no
[Languages]
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
[Tasks]
Name: "exemplos"; Description: "Incluir cinco notas de exemplo no primeiro uso do globo"; Check: FirstRun
Name: "desktopicon"; Description: "Criar atalho na área de trabalho"; Flags: unchecked
Name: "nexo"; Description: "Abrir o NEXO flutuante ao iniciar pelo atalho"
[Files]
Source: "{#Bundle}\{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Bundle}\BESTMIND-Mini\bestmind.exe"; DestDir: "{app}\BESTMIND-Mini"; Flags: ignoreversion
Source: "{#Bundle}\BESTMIND-Mini\LICENSE"; DestDir: "{app}\BESTMIND-Mini"; Flags: ignoreversion
Source: "{#Bundle}\BESTMIND-Mini\THIRD_PARTY_NOTICES.md"; DestDir: "{app}\BESTMIND-Mini"; Flags: ignoreversion
Source: "{#Bundle}\Licencas\*OFL.txt"; DestDir: "{app}\Licencas"; Flags: ignoreversion
Source: "{#Bundle}\LEIA-ME.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "Nota-exemplo.md"; DestDir: "{localappdata}\MuseNexus\Notas"; Flags: onlyifdoesntexist uninsneveruninstall; Tasks: exemplos; Check: FirstRun
Source: "assets\exemplos\*.md"; DestDir: "{localappdata}\MuseNexus\Notas"; Flags: onlyifdoesntexist uninsneveruninstall; Tasks: exemplos; Check: FirstRun
[Icons]
Name: "{group}\{#Product}"; Filename: "{app}\{#Exe}"; Parameters: "{code:Args}"
Name: "{userdesktop}\{#Product}"; Filename: "{app}\{#Exe}"; Parameters: "{code:Args}"; Tasks: desktopicon
[Run]
Filename: "{app}\{#Exe}"; Parameters: "{code:Args}"; Description: "Abrir MUSE AI Interface"; Flags: nowait postinstall skipifsilent
[Code]
var Seed: Boolean;
function InitializeSetup(): Boolean;
begin
  Seed := not DirExists(ExpandConstant('{localappdata}\MuseNexus\Notas'));
  Result := True;
end;

function FirstRun(): Boolean;
begin
  Result := Seed;
end;

function Args(Param: String): String;
begin
  if WizardIsTaskSelected('nexo') then Result := '--nexo' else Result := '';
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if FileExists(ExpandConstant('{app}\portable.flag')) then
    Result := 'Selecione uma pasta diferente da versão portátil.';
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if (CurPageID = wpSelectDir) and FileExists(ExpandConstant('{app}\portable.flag')) then
  begin
    MsgBox('Selecione uma pasta diferente da versão portátil.', mbError, MB_OK);
    Result := False;
  end;
end;
