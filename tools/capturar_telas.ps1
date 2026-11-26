# Captura as telas usadas no Manual de Uso (docs/manual/img).
#
# Cria arquivos de exemplo em %TEMP%\rhash-exemplos, abre o executável de release
# com esses arquivos, aciona os botões via UI Automation (o egui expõe AccessKit)
# e captura a área da janela com PrintWindow (funciona mesmo com a janela em segundo plano).
#
# Uso (na raiz do projeto, após "cargo build --release"):
#   powershell -ExecutionPolicy Bypass -File tools\capturar_telas.ps1

$ErrorActionPreference = 'Stop'
$env:LIB = $null   # evita falha do Add-Type com caminhos LIB inválidos
$raiz = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $raiz 'target\release\calculadora-hash.exe'
$saida = Join-Path $raiz 'docs\manual\img'
New-Item -ItemType Directory -Force $saida | Out-Null

Add-Type -AssemblyName System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type @"
using System; using System.Runtime.InteropServices;
public class RHashCap {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
"@
[RHashCap]::SetProcessDPIAware() | Out-Null

# --- arquivos de exemplo -----------------------------------------------------
$ex = Join-Path $env:PUBLIC 'Documents\Exemplos rHash'   # pasta neutra (sem nome de usuário)
if (Test-Path $ex) { Remove-Item -Recurse -Force $ex }
New-Item -ItemType Directory $ex | Out-Null
$rnd = New-Object System.Random 42
function NovoArquivo($nome, $mb) {
    $buf = New-Object byte[] (1MB)
    $fs = [System.IO.File]::Create((Join-Path $ex $nome))
    for ($i = 0; $i -lt $mb; $i++) { $rnd.NextBytes($buf); $fs.Write($buf, 0, $buf.Length) }
    $fs.Close()
}
NovoArquivo 'Sistema_Setup_v2.1.exe' 48
Copy-Item (Join-Path $ex 'Sistema_Setup_v2.1.exe') (Join-Path $ex 'Sistema_Setup_v2.1 (copia).exe')
NovoArquivo 'Contrato_assinado.pdf' 3
NovoArquivo 'Backup_completo.zip' 1200
NovoArquivo 'Planilha_custos.xlsx' 1
# .txt antigo com hash diferente, para demonstrar o alerta de divergência
Set-Content -Encoding ascii (Join-Path $ex 'Contrato_assinado.pdf.sha256.txt') `
    ('0' * 64 + ' *Contrato_assinado.pdf')
$arquivos = 'Sistema_Setup_v2.1.exe', 'Contrato_assinado.pdf', 'Backup_completo.zip',
            'Sistema_Setup_v2.1 (copia).exe', 'Planilha_custos.xlsx' | ForEach-Object { Join-Path $ex $_ }

# --- funções -----------------------------------------------------------------
function Janela { (Get-Process calculadora-hash | Select-Object -First 1).MainWindowHandle }
function Capturar($nome) {
    Start-Sleep -Milliseconds 700
    $h = Janela
    $r = New-Object RHashCap+RECT
    [RHashCap]::GetClientRect($h, [ref]$r) | Out-Null
    $bmp = New-Object System.Drawing.Bitmap ($r.R), ($r.B)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $dc = $g.GetHdc(); [RHashCap]::PrintWindow($h, $dc, 3) | Out-Null; $g.ReleaseHdc($dc)
    $bmp.Save((Join-Path $saida "$nome.png")); $g.Dispose(); $bmp.Dispose()
    "capturada: $nome"
}
function Acionar($texto) {
    $root = [System.Windows.Automation.AutomationElement]::FromHandle((Janela))
    $todos = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants,
        [System.Windows.Automation.Condition]::TrueCondition)
    foreach ($e in $todos) {
        if ($e.Current.Name -like "*$texto*" -and
            $e.Current.ControlType.ProgrammaticName -eq 'ControlType.Button') {
            $e.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); return
        }
    }
    throw "Botão não encontrado: $texto"
}
function Selecionar($texto) {
    $root = [System.Windows.Automation.AutomationElement]::FromHandle((Janela))
    $todos = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants,
        [System.Windows.Automation.Condition]::TrueCondition)
    foreach ($e in $todos) {
        if ($e.Current.Name -eq $texto) {
            $pat = $null
            if ($e.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pat)) { $pat.Invoke(); return }
            if ($e.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$pat)) { $pat.Select(); return }
            if ($e.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$pat)) { $pat.Toggle(); return }
        }
    }
    throw "Item não encontrado: $texto"
}
function Abrir($argumentos) {
    Get-Process calculadora-hash -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Milliseconds 500
    if ($argumentos) { Start-Process $exe -ArgumentList ($argumentos | ForEach-Object { "`"$_`"" }) }
    else { Start-Process $exe }
    Start-Sleep -Seconds 3
}

# --- telas -------------------------------------------------------------------
Abrir $null
Capturar '01-tela-inicial'

Abrir $arquivos
Capturar '02-arquivos-adicionados'

Acionar 'Calcular hash'
Start-Sleep -Milliseconds 300
Capturar '03-calculando'
Start-Sleep -Seconds 12
Capturar '04-calculo-concluido'

Acionar 'Comparar hashes'
Capturar '05-comparacao'
Selecionar 'Contrato_assinado.pdf'
Capturar '05b-divergencia-txt'

Acionar 'Sobre'
Capturar '06-sobre'

Get-Process calculadora-hash -ErrorAction SilentlyContinue | Stop-Process -Force
Remove-Item -Recurse -Force $ex
"Telas salvas em $saida"
