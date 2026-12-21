# Temporary standard-user fixture support. Never use it on a personal computer.
function Assert-SmokeHostedController {
    if(!$IsWindows -or ![Environment]::UserInteractive -or $env:GITHUB_ACTIONS -cne 'true' -or
        $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or $env:GITHUB_REPOSITORY -cne 'ABambony/noivard-browser'){
        throw 'Requires an interactive disposable NOIVARD GitHub-hosted Windows runner'
    }
    $identity=[Security.Principal.WindowsIdentity]::GetCurrent()
    try {
        if(![Security.Principal.WindowsPrincipal]::new($identity).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)){
            throw 'Runner controller must be able to create and clean a local standard account'
        }
    } finally {$identity.Dispose()}
    if(!('SmokeStandardUser' -as [type])){Add-Type -Path (Join-Path $PSScriptRoot 'smoke-standard-user.cs')}
}

function New-SmokeStandardAccount {
    Assert-SmokeHostedController
    $id=[guid]::NewGuid().ToString('N')
    $name='nvsmk'+$id.Substring(0,12)
    $random=[byte[]]::new(28)
    [Security.Cryptography.RandomNumberGenerator]::Fill($random)
    try {$password=ConvertTo-SecureString ('Aa7!'+[Convert]::ToBase64String($random)) -AsPlainText -Force}
    finally {[Array]::Clear($random,0,$random.Length)}
    $user=$null
    try {
        $user=New-LocalUser -Name $name -Password $password -AccountExpires ((Get-Date).AddHours(1)) -Description 'Disposable NOIVARD standard smoke'
        $users=Get-LocalGroup -SID 'S-1-5-32-545'
        $admins=Get-LocalGroup -SID 'S-1-5-32-544'
        if(!(Get-LocalGroupMember -Group $users | Where-Object {$_.SID.Value -ceq $user.SID.Value})){
            Add-LocalGroupMember -Group $users -Member $user
        }
        if(Get-LocalGroupMember -Group $admins | Where-Object {$_.SID.Value -ceq $user.SID.Value}){
            throw 'Disposable smoke user must not be administrator'
        }
        [pscustomobject]@{User=$user;Sid=$user.SID;Secret=$password}
    } catch {
        try {if($user){Remove-LocalUser -SID $user.SID}} finally {$password.Dispose()}
        throw
    }
}

function New-SmokePrivateDirectory {
    param([Parameter(Mandatory)][string]$Path,[Parameter(Mandatory)][Security.Principal.SecurityIdentifier]$Sid,
          [switch]$Writable,[switch]$Evidence,[string[]]$EvidenceFiles=@())
    if(($Writable -and $Evidence) -or (!$Evidence -and $EvidenceFiles.Count) -or
       @($EvidenceFiles | Where-Object {$_ -cnotmatch '\A[a-z0-9][a-z0-9-]{0,50}\.(?:txt|json)\z'}).Count){
        throw 'Invalid fixture directory ACL inputs'
    }
    if(Test-Path -LiteralPath $Path){throw 'Refusing to reuse a fixture directory'}
    $dir=New-Item -Path $Path -ItemType Directory
    $acl=Get-Acl -LiteralPath $dir.FullName
    $acl.SetAccessRuleProtection($true,$false)
    $identity=[Security.Principal.WindowsIdentity]::GetCurrent()
    try {$ourSid=$identity.User} finally {$identity.Dispose()}
    $system=[Security.Principal.SecurityIdentifier]::new('S-1-5-18')
    $inherit=[Security.AccessControl.InheritanceFlags]'ContainerInherit,ObjectInherit'
    foreach($admin in @($ourSid,$system)){
        $acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new(
            $admin,'FullControl',$inherit,'None','Allow'))
    }
    $workerRights=if($Writable){'Modify'}elseif($Evidence -and !$EvidenceFiles.Count){
        'ReadAndExecute,CreateFiles'
    }else{'ReadAndExecute'}
    $workerInheritance=if($Evidence){'None'}else{$inherit}
    $acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new(
        $Sid,$workerRights,$workerInheritance,'None','Allow'))
    if($Evidence -and !$EvidenceFiles.Count){
        # Atomic worker handoffs may rename their own files, but the evidence
        # directory itself has no Delete, attributes-write or mkdir permission.
        $acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new(
            $Sid,'Modify','ObjectInherit','InheritOnly','Allow'))
    }
    Set-Acl -LiteralPath $dir.FullName -AclObject $acl
    foreach($leaf in $EvidenceFiles){
        # General smoke has a fixed manifest: controller-owned files may be
        # truncated/appended by the worker, never replaced, renamed or linked in.
        $file=New-Item -Path (Join-Path $dir.FullName $leaf) -ItemType File
        $entryAcl=Get-Acl -LiteralPath $file.FullName
        $entryAcl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new(
            $Sid,'Read,Write,Synchronize','Allow'))
        Set-Acl -LiteralPath $file.FullName -AclObject $entryAcl
    }
    $dir.FullName
}

function Start-SmokeStandardWorker {
    param([Parameter(Mandatory)]$Account,[Parameter(Mandatory)][string]$ScriptPath)
    Assert-SmokeHostedController
    $engine=(Get-Item -LiteralPath (Join-Path $PSHOME pwsh.exe)).FullName
    $script=Get-Item -LiteralPath $ScriptPath
    if($script.PSIsContainer -or ($script.Attributes -band [IO.FileAttributes]::ReparsePoint)){
        throw 'Expected a real staged PowerShell entry point'
    }
    [SmokeStandardUser]::Launch($Account.User.Name,$Account.Sid.Value,$Account.Secret,$engine,$script.FullName)
}

function Remove-SmokeStandardAccount {
    param([Parameter(Mandatory)]$Account)
    try {
        Assert-SmokeHostedController
        $actual=Get-LocalUser -SID $Account.Sid
        if($actual.Name -cne $Account.User.Name -or $actual.Name -cnotmatch '\Anvsmk[a-f0-9]{12}\z'){
            throw 'Cleanup refused a non-fixture account'
        }
        Disable-LocalUser -SID $Account.Sid
        $deadline=[DateTime]::UtcNow.AddSeconds(18)
        do {
            $null=[SmokeStandardUser]::StopAccountProcesses($Account.Sid.Value)
            $profile=@(Get-CimInstance Win32_UserProfile -Filter "SID='$($Account.Sid.Value)'")
            if($profile.Count -le 1 -and ($profile.Count -eq 0 -or !$profile[0].Loaded)){break}
            Start-Sleep -Milliseconds 500
        }while([DateTime]::UtcNow -lt $deadline)
        if($profile.Count -gt 1 -or ($profile.Count -eq 1 -and $profile[0].Loaded)){
            throw 'Fixture standard profile did not unload; left disabled on disposable runner'
        }
        if($profile.Count -eq 1){
            $path=$profile[0].LocalPath
            $systemProfileRoot=[IO.Path]::GetFullPath((Join-Path $env:SystemDrive 'Users'))
            if($profile[0].Special -or !$path -or
               [IO.Path]::GetDirectoryName([IO.Path]::GetFullPath($path)) -ine $systemProfileRoot -or
               (Get-Item -LiteralPath $path -Force).Attributes -band [IO.FileAttributes]::ReparsePoint){
                throw 'Refusing to remove an unexpected fixture profile path'
            }
            $profile[0] | Remove-CimInstance
        }
        Remove-LocalUser -SID $Account.Sid
    } finally {$Account.Secret.Dispose()}
}
