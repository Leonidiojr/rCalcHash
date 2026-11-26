; Script do instalador Inno Setup para a Calculadora de Hash (rHash).
; Gerado pelo Inno Setup Script Wizard e adaptado ao projeto.
; Os caminhos são relativos à pasta deste script (raiz do projeto).
;
; Antes de compilar o instalador, gere o executável:
;   cargo build --release

#define MyAppName "rHash"
#define MyAppVersion "0.1.0"
#define MyAppPublisher "Leonidio Alves de Moraes Junior"
#define MyAppExeName "calculadora-hash.exe"
#define DoubleAmp(Value) StringChange(Value, "&", "&&")
#define EscapeConstArgument(Value) StringChange(StringChange(StringChange(Value, "%", "%25"), ",", "%2c"), "}", "%7d")

[Setup]
; AppId identifica unicamente esta aplicação. Não reutilize em outros instaladores
; e mantenha o mesmo valor nas próximas versões (para atualizar a instalação existente).
AppId={{9CB10AEB-BB74-452C-8F61-C7EDA9E0763D}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppCopyright=Copyright (c) 2026 {#MyAppPublisher}. Licença MIT.
VersionInfoVersion={#MyAppVersion}
VersionInfoDescription=Instalador da Calculadora de Hash ({#MyAppName})
DefaultDirName={autopf}\{#MyAppName}
UninstallDisplayIcon={app}\{#MyAppExeName}
SetupIconFile=assets\rhash.ico
; O executável é compilado para x64.
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
LicenseFile=LICENSE
; Instala apenas para o usuário atual, sem exigir administrador.
; Remova a linha abaixo para instalar para todos os usuários.
PrivilegesRequired=lowest
; O instalador é gerado em target\instalador (pasta já ignorada pelo Git).
OutputDir=target\instalador
OutputBaseFilename=CalculadoraHash-{#MyAppVersion}-setup
SolidCompression=yes
WizardStyle=modern windows11

[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
; A licença MIT exige que o aviso de copyright acompanhe as cópias distribuídas.
Source: "LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "docs\Manual de Uso.pdf"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autoprograms}\{#MyAppName} - Manual de Uso"; Filename: "{app}\Manual de Uso.pdf"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#DoubleAmp(MyAppName)}}"; Flags: nowait postinstall skipifsilent
