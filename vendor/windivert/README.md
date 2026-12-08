# Bundled WinDivert 2.2.2 (x64)

`WinDivert.dll` and `WinDivert64.sys` are unmodified copies from the x64 folder of
`WinDivert-2.2.2-A.zip`, the official release published by the WinDivert author:
https://github.com/basil00/WinDivert/releases/tag/v2.2.2

SHA-256 (checked by the `bundled` unit tests):

    WinDivert.dll    C1E060EE19444A259B2162F8AF0F3FE8C4428A1C6F694DCE20DE194AC8D7D9A2
    WinDivert64.sys  8DA085332782708D8767BCACE5327A6EC7283C17CFB85E40B03CD2323A90DDC2

WinDivert is copyright basil00 and dual-licensed under the GNU LGPL v3 and GPL v2.
Its source code and full license texts are at https://github.com/basil00/WinDivert.
lobbyguard loads it as a separate DLL; to use a different build, place your own
WinDivert.dll and WinDivert64.sys next to lobbyguard.exe and they are used instead.
