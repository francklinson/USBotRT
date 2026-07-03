# Npcap SDK Import Libraries

These files are extracted from the [Npcap SDK](https://npcap.com/#download).

- `wpcap.lib` — WinPcap API import library (for linking)
- `Packet.lib` — Packet.dll import library (for linking)

**For developers:** These are pre-extracted from `npcap-sdk-1.16.zip` (x64).  
If you need ARM64 or x86 support, download the SDK and place the appropriate `.lib` files here.

**For end users:** These files are NOT needed at runtime.  
End users only need Npcap installed, which provides `wpcap.dll` in `C:\Windows\System32\`.
