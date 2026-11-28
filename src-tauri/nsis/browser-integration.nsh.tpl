; {{DEFINES_INCLUDE}} ? replaced by generate-nsis-defines.mjs at build time
; Browser integration hooks for Tauri NSIS installer


; Native Messaging Host 由浏览器启动并**常驻**：Chrome 拉起 koru-nmh.exe 后会一直
; 持有进程等待扩展消息。安装程序覆盖这个 exe 时 Windows 会拒绝写入，`File` 会弹出
; 「无法打开要写入的文件 / 中止·重试·忽略」。这里在拷贝前先结束它——Chrome 下次
; 发消息时会按注册表路径重新拉起，不需要用户手动做什么。
!macro NSIS_HOOK_PREINSTALL
  ; 用绝对路径：安装程序不一定继承完整的 PATH（尤其是从资源管理器启动时）。
  nsExec::Exec '"$SYSDIR\taskkill.exe" /F /IM "${NATIVE_HOST_EXE}"'
  Pop $0
  ; 进程不存在时 taskkill 返回非 0，属正常情况，不提示。
  ; 稍等文件句柄释放，否则紧接着的 File 仍可能撞上占用。
  Sleep 300
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; --- Extension (version-gated copy) ---
  ; 只比版本号不够：目录里可能残留 version.txt 但文件缺失（上次安装中断、
  ; 手动删除等），那样版本相同就会永久跳过复制，扩展目录一直是空的。
  ; 因此必须同时确认 manifest.json 和 dist\service.js 存在。
  IfFileExists "$LOCALAPPDATA\Koru\Extension\manifest.json" 0 _ext_copy
  IfFileExists "$LOCALAPPDATA\Koru\Extension\dist\service.js" 0 _ext_copy
  IfFileExists "$LOCALAPPDATA\Koru\Extension\version.txt" 0 _ext_copy
  FileOpen $0 "$LOCALAPPDATA\Koru\Extension\version.txt" r
  FileRead $0 $1
  FileClose $0
  ; Strip trailing \r\n (TextFunc.nsh's TrimNewLines isn't available in Tauri's NSIS context)
  StrCpy $1 $1 -2
  StrCmp "$1" "${VERSION}" _ext_done _ext_copy

_ext_copy:
  RMDir /r "$LOCALAPPDATA\Koru\Extension"
  CreateDirectory "$LOCALAPPDATA\Koru\Extension"
  SetOutPath "$LOCALAPPDATA\Koru\Extension"
  File /r "${RESOURCE_DIR}\extension\*.*"
  ; version.txt 是「拷贝已完成」的标记，必须在所有文件落地后再写：
  ; 否则中途失败（文件被占用等）会留下带版本号的半成品目录，下次安装又被跳过。
  Delete "$LOCALAPPDATA\Koru\Extension\version.txt"
  FileOpen $0 "$LOCALAPPDATA\Koru\Extension\version.txt" w
  FileWrite $0 "${VERSION}$\r$\n"
  FileClose $0
_ext_done:

  ; --- Native Messaging Host (installed alongside Koru.exe so the host can
  ; locate the desktop app via its own executable path) ---
  CreateDirectory "$INSTDIR\NativeMessagingHosts"
  SetOutPath "$INSTDIR\NativeMessagingHosts"
  File /nonfatal "${RESOURCE_DIR}\nmh\${NATIVE_HOST_EXE}"

  ; --- Generate manifest.json ---
  FileOpen $0 "$INSTDIR\NativeMessagingHosts\${NATIVE_HOST_NAME}.json" w
  FileWrite $0 '{$\r$\n'
  FileWrite $0 '  "name": "${NATIVE_HOST_NAME}",$\r$\n'
  FileWrite $0 '  "description": "Koru Native Messaging Host",$\r$\n'
  ; Relative path: manifest and host exe always share a directory, and NSIS
  ; cannot escape $INSTDIR's backslashes for JSON, so an absolute path here
  ; would produce invalid JSON.
  FileWrite $0 '  "path": "${NATIVE_HOST_EXE}",$\r$\n'
  FileWrite $0 '  "type": "stdio",$\r$\n'
  FileWrite $0 '  "allowed_origins": [${BROWSER_EXTENSION_ALLOWED_ORIGINS}]$\r$\n'
  FileWrite $0 '}$\r$\n'
  FileClose $0

  ; --- Registry (Chrome + Edge) ---
  WriteRegStr HKCU "Software\Google\Chrome\NativeMessagingHosts\${NATIVE_HOST_NAME}" \
    "" "$INSTDIR\NativeMessagingHosts\${NATIVE_HOST_NAME}.json"
  WriteRegStr HKCU "Software\Microsoft\Edge\NativeMessagingHosts\${NATIVE_HOST_NAME}" \
    "" "$INSTDIR\NativeMessagingHosts\${NATIVE_HOST_NAME}.json"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  RMDir /r "$LOCALAPPDATA\Koru\Extension"
  RMDir /r "$INSTDIR\NativeMessagingHosts"
  ; Clean up host files left by installers before the directory layout change
  RMDir /r "$LOCALAPPDATA\Koru\NativeMessagingHosts"
  DeleteRegKey HKCU "Software\Google\Chrome\NativeMessagingHosts\${NATIVE_HOST_NAME}"
  DeleteRegKey HKCU "Software\Microsoft\Edge\NativeMessagingHosts\${NATIVE_HOST_NAME}"
!macroend
