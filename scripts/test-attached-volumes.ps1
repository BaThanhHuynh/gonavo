param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Internal)

$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:GONAVO_TEST_RUNNER -ne 'github-hosted') {
    throw 'Chỉ chạy trên máy Windows tạm do GitHub cấp.'
}

function Wait-VolumeResult([string]$Name, [string]$Expected, [string]$Scope) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        $params = @('q', $Name, '--files', '--exact', '--json')
        if ($Scope) { $params += @('--in', $Scope) }
        $raw = & $Exe @params
        $code = $LASTEXITCODE
        if ($code -eq 1 -and !$Expected) { return }
        if ($code -eq 0 -and $Expected) {
            $hits = @($raw | Out-String | ConvertFrom-Json)
            if ($hits.Count -eq 1 -and $hits[0].path -eq $Expected -and $hits[0].size -eq 7) {
                Write-Host "Đã tìm đúng tệp $Name sau $($timer.ElapsedMilliseconds) ms."
                return
            }
        }
        Start-Sleep -Milliseconds 300
    } while ($timer.Elapsed.TotalSeconds -lt 25)
    throw "Kết quả không khớp cho $Name, mã $code, dữ liệu $raw."
}

function Measure-InternalLookup {
    $times = foreach ($i in 1..9) {
        $timer = [Diagnostics.Stopwatch]::StartNew()
        $hit = & $Exe q ([IO.Path]::GetFileName($Internal)) --files --exact --in $env:PUBLIC
        if ($LASTEXITCODE -ne 0 -or $hit -ne $Internal) { throw 'Mất kết quả trên ổ trong máy.' }
        $timer.ElapsedMilliseconds
    }
    Write-Host "Trung vị 9 lượt tìm trên ổ trong máy là $(($times | Sort-Object)[4]) ms."
}

function Invoke-VolumeTest([string]$Format, [string]$Letter) {
    $key = [guid]::NewGuid().ToString('N')
    $image = Join-Path $env:RUNNER_TEMP "$key.vhdx"
    $script = Join-Path $env:RUNNER_TEMP "$key.txt"
    $root = "$Letter" + ':\'
    if ([IO.Directory]::Exists($root) -or (Test-Path -LiteralPath $image)) { throw 'Đích thử đã tồn tại.' }
    $first = "$key-old.txt"
    $last = "$key-new.txt"
    Write-Host "Kiểm tra $Format tại $root"
    try {
        @("create vdisk file=""$image"" maximum=128 type=expandable", "select vdisk file=""$image""", 'attach vdisk') |
            Set-Content -LiteralPath $script -Encoding ASCII
        diskpart.exe /s $script
        if ($LASTEXITCODE -ne 0) { throw 'Không tạo được ổ thử.' }
        $disk = Get-DiskImage -ImagePath $image | Get-Disk
        if (!$disk -or $disk.Count -gt 1 -or $disk.IsBoot -or $disk.IsSystem -or $disk.Size -ne 128MB -or $disk.PartitionStyle -ne 'RAW') {
            throw 'Ổ đĩa không phải ảnh trống vừa tạo.'
        }
        $partition = $disk | Initialize-Disk -PartitionStyle MBR -PassThru |
            New-Partition -UseMaximumSize -DriveLetter $Letter
        if ($partition.DiskNumber -ne $disk.Number) { throw 'Phân vùng nằm ngoài ảnh thử.' }
        $partition | Format-Volume -FileSystem $Format -NewFileSystemLabel 'GonavoTest' -Confirm:$false | Out-Null
        $folder = New-Item -ItemType Directory -Path (Join-Path $root 'Tài liệu')
        $path = Join-Path $folder.FullName $first
        [IO.File]::WriteAllText($path, 'example')
        Wait-VolumeResult $first $path $folder.FullName
        Wait-VolumeResult $first $path
        Rename-Item -LiteralPath $path -NewName $last
        Wait-VolumeResult $last (Join-Path $folder.FullName $last) $root
        Wait-VolumeResult $first ''
        foreach ($n in 1..1000) { [IO.File]::WriteAllText((Join-Path $folder.FullName "data$n.txt"), 'sample') }
        Start-Sleep -Milliseconds 800
        Measure-InternalLookup
        $found = & $Exe q ([IO.Path]::GetFileName($Internal)) --files --exact
        if ($LASTEXITCODE -ne 0 -or $found -ne $Internal) { throw 'Không tìm thấy tệp nội bộ khi ổ ngoài bận.' }
        $volume = mountvol.exe $root /L
        if ($volume -notmatch '\{([0-9a-f-]{36})\}') { throw 'Không xác định được mã ổ thử.' }
        $cache = Join-Path ([Environment]::SystemDirectory) 'config\systemprofile\AppData\Local\GonavoService'
        $snapshot = Join-Path $cache "$($Matches[1]).bin"
        Restart-Service -Name Gonavo
        Wait-VolumeResult $last (Join-Path $folder.FullName $last) $root
        if (Test-Path -LiteralPath $snapshot) { throw 'Dịch vụ đã lưu chỉ mục của ổ ngoài xuống đĩa.' }
        Write-Host "Đã nhận lại ổ $Format sau khi khởi động dịch vụ và không ghi bản lưu."
    } finally {
        if (Test-Path -LiteralPath $image) {
            if ((Get-DiskImage -ImagePath $image).Attached) { Dismount-DiskImage -ImagePath $image | Out-Null }
            Remove-Item -LiteralPath $image
        }
        if (Test-Path -LiteralPath $script) { Remove-Item -LiteralPath $script }
    }
    Start-Sleep -Milliseconds 1100
    Wait-VolumeResult $last ''
}

$free = 90..69 | ForEach-Object { [char]$_ } | Where-Object { ![IO.Directory]::Exists("$_" + ':\') } | Select-Object -First 1
if (!$free) { throw 'Không có ký tự ổ trống.' }
Measure-InternalLookup
foreach ($fs in 'FAT32', 'exFAT', 'NTFS') { Invoke-VolumeTest $fs $free }
