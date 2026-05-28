; Tauri 2.x NSIS template — browser integration
;
; This file is prepended to the generated NSIS script via bundle.windows.nsis.template.
; Defines are written to defines.nsh by build-release.ps1 before cargo tauri build runs.


!macro customInstallSection
  ; --- Extension (version-gated copy) ---
  IfFileExists "$LOCALAPPDATA\VideoTool\Extension\version.txt" 0 _ext_copy
  FileOpen $R0 "$LOCALAPPDATA\VideoTool\Extension\version.txt" r
  FileRead $R0 $R1
  FileClose $R0
  ; Strip trailing \r\n (TextFunc.nsh's TrimNewLines isn't available)
  StrCpy $R1 $R1 -2
  StrCmp "$R1" "${VERSION}" _ext_done _ext_copy

_ext_copy:
  RMDir /r "$LOCALAPPDATA\VideoTool\Extension"
  CreateDirectory "$LOCALAPPDATA\VideoTool\Extension"
  SetOutPath "$LOCALAPPDATA\VideoTool\Extension"
  File /r "${RESOURCE_DIR}\extension\*.*"
_ext_done:

  ; --- Native Messaging Host ---
  CreateDirectory "$LOCALAPPDATA\VideoTool\NativeMessagingHosts"
  SetOutPath "$LOCALAPPDATA\VideoTool\NativeMessagingHosts"
  File /nonfatal "${RESOURCE_DIR}\nmh\${NATIVE_HOST_EXE}"

  ; --- Generate manifest.json ---
  FileOpen $R0 "$LOCALAPPDATA\VideoTool\NativeMessagingHosts\${NATIVE_HOST_NAME}.json" w
  FileWrite $R0 '{$\r$\n'
  FileWrite $R0 '  "name": "${NATIVE_HOST_NAME}",$\r$\n'
  FileWrite $R0 '  "description": "Video Tool Native Messaging Host",$\r$\n'
  FileWrite $R0 '  "path": "$LOCALAPPDATA\\VideoTool\\NativeMessagingHosts\\${NATIVE_HOST_EXE}",$\r$\n'
  FileWrite $R0 '  "type": "stdio",$\r$\n'
  FileWrite $R0 '  "allowed_origins": ["chrome-extension://${BROWSER_EXTENSION_ID}/"]$\r$\n'
  FileWrite $R0 '}$\r$\n'
  FileClose $R0

  ; --- Registry (Chrome + Edge) ---
  WriteRegStr HKCU "Software\Google\Chrome\NativeMessagingHosts\${NATIVE_HOST_NAME}" \
    "" "$LOCALAPPDATA\VideoTool\NativeMessagingHosts\${NATIVE_HOST_NAME}.json"
  WriteRegStr HKCU "Software\Microsoft\Edge\NativeMessagingHosts\${NATIVE_HOST_NAME}" \
    "" "$LOCALAPPDATA\VideoTool\NativeMessagingHosts\${NATIVE_HOST_NAME}.json"
!macroend

!macro customUninstallSection
  RMDir /r "$LOCALAPPDATA\VideoTool\Extension"
  RMDir /r "$LOCALAPPDATA\VideoTool\NativeMessagingHosts"
  DeleteRegKey HKCU "Software\Google\Chrome\NativeMessagingHosts\${NATIVE_HOST_NAME}"
  DeleteRegKey HKCU "Software\Microsoft\Edge\NativeMessagingHosts\${NATIVE_HOST_NAME}"
!macroend
