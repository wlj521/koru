!include "D:\code\web-project\video-tool\src-tauri\nsis\defines.nsh"









; Browser integration hooks for Tauri NSIS installer
; Called automatically via NSIS_HOOK_POSTINSTALL / NSIS_HOOK_POSTUNINSTALL
; NOTE: scripts/generate-nsis-defines.mjs injects !include "defines.nsh" at build time


!macro NSIS_HOOK_POSTINSTALL
  ; --- Extension (version-gated copy) ---
  IfFileExists "$LOCALAPPDATA\VideoTool\Extension\version.txt" 0 _ext_copy
  FileOpen $0 "$LOCALAPPDATA\VideoTool\Extension\version.txt" r
  FileRead $0 $1
  FileClose $0
  ; Strip trailing \r\n (TextFunc.nsh's TrimNewLines isn't available in Tauri's NSIS context)
  StrCpy $1 $1 -2
  StrCmp "$1" "${VERSION}" _ext_done _ext_copy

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
  FileOpen $0 "$LOCALAPPDATA\VideoTool\NativeMessagingHosts\${NATIVE_HOST_NAME}.json" w
  FileWrite $0 '{$\r$\n'
  FileWrite $0 '  "name": "${NATIVE_HOST_NAME}",$\r$\n'
  FileWrite $0 '  "description": "Video Tool Native Messaging Host",$\r$\n'
  FileWrite $0 '  "path": "$LOCALAPPDATA\\VideoTool\\NativeMessagingHosts\\${NATIVE_HOST_EXE}",$\r$\n'
  FileWrite $0 '  "type": "stdio",$\r$\n'
  FileWrite $0 '  "allowed_origins": ["chrome-extension://${BROWSER_EXTENSION_ID}/"]$\r$\n'
  FileWrite $0 '}$\r$\n'
  FileClose $0

  ; --- Registry (Chrome + Edge) ---
  WriteRegStr HKCU "Software\Google\Chrome\NativeMessagingHosts\${NATIVE_HOST_NAME}" \
    "" "$LOCALAPPDATA\VideoTool\NativeMessagingHosts\${NATIVE_HOST_NAME}.json"
  WriteRegStr HKCU "Software\Microsoft\Edge\NativeMessagingHosts\${NATIVE_HOST_NAME}" \
    "" "$LOCALAPPDATA\VideoTool\NativeMessagingHosts\${NATIVE_HOST_NAME}.json"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  RMDir /r "$LOCALAPPDATA\VideoTool\Extension"
  RMDir /r "$LOCALAPPDATA\VideoTool\NativeMessagingHosts"
  DeleteRegKey HKCU "Software\Google\Chrome\NativeMessagingHosts\${NATIVE_HOST_NAME}"
  DeleteRegKey HKCU "Software\Microsoft\Edge\NativeMessagingHosts\${NATIVE_HOST_NAME}"
!macroend
