#Requires -Version 5.1
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $RepoRoot

try {
    Write-Host "==> [1/4] 检查并刷新多规格球形金色魔晶石图标资产..." -ForegroundColor Cyan
    if (-not (Test-Path "assets\icons\icon.ico")) {
        cargo run --example gen_icons
        if ($LASTEXITCODE -ne 0) { throw "生成图标资产失败" }
    }

    Write-Host "==> [2/4] 检查 cargo-packager 是否已安装..." -ForegroundColor Cyan
    if (-not (Get-Command cargo-packager -ErrorAction SilentlyContinue)) {
        throw "未找到 cargo-packager，请先执行: cargo install cargo-packager --locked"
    }

    Write-Host "==> [3/4] 编译 Release 优化版本（LTO + Strip）..." -ForegroundColor Cyan
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "Release 构建失败" }

    Write-Host "==> [4/4] 打包 Windows 标准 NSIS 安装向导包..." -ForegroundColor Cyan
    cargo packager --release --formats nsis
    if ($LASTEXITCODE -ne 0) { throw "NSIS 打包失败" }

    # 统一将产物文件名规范为 LanDrop_<version>_x64-setup.exe
    Get-ChildItem -Path "dist" -Filter "lan-drop_*-setup.exe" | ForEach-Object {
        $targetName = $_.Name -replace '^lan-drop_', 'LanDrop_'
        Move-Item -Path $_.FullName -Destination (Join-Path "dist" $targetName) -Force
    }

    Write-Host "`n打包完成，产物清单：" -ForegroundColor Green
    Get-ChildItem -Path "dist" -Filter "LanDrop_*-setup.exe" | Format-Table Name, @{Name="Size(MB)";Expression={[math]::Round($_.Length / 1MB, 2)}}, LastWriteTime
}
finally {
    Pop-Location
}
