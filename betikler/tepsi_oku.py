"""Saatin yanındaki simgelerin adlarını, uygulamayla aynı sırada JSON yazar (salt okunur)."""
import json
import ctypes as C,ctypes.wintypes as W,struct,sys
sys.stdout.reconfigure(encoding="utf8")
u,k=C.windll.user32,C.windll.kernel32
u.FindWindowW.restype=u.FindWindowExW.restype=W.HWND;u.FindWindowExW.argtypes=[W.HWND,W.HWND,W.LPCWSTR,W.LPCWSTR]
k.OpenProcess.restype=W.HANDLE;k.VirtualAllocEx.restype=C.c_void_p;k.VirtualAllocEx.argtypes=[W.HANDLE,C.c_void_p,C.c_size_t,W.DWORD,W.DWORD]
k.VirtualFreeEx.argtypes=[W.HANDLE,C.c_void_p,C.c_size_t,W.DWORD]
k.ReadProcessMemory.argtypes=[W.HANDLE,C.c_void_p,C.c_void_p,C.c_size_t,C.c_void_p]
u.SendMessageW.argtypes=[W.HWND,W.UINT,C.c_size_t,C.c_ssize_t]
t=u.FindWindowW("Shell_TrayWnd",None);n=u.FindWindowExW(t,None,"TrayNotifyWnd",None);pg=u.FindWindowExW(n,None,"SysPager",None)
bars=[("ana",u.FindWindowExW(pg,None,"ToolbarWindow32",None)),("taşan",u.FindWindowExW(u.FindWindowW("NotifyIconOverflowWindow",None),None,"ToolbarWindow32",None)),("yeni",u.FindWindowExW(n,None,"ToolbarWindow32",None))]; bars=[bars[1],bars[2],bars[0]]; names=[]
for nm,b in bars:
    if not b: continue
    pid=W.DWORD();u.GetWindowThreadProcessId(W.HWND(b),C.byref(pid));h=k.OpenProcess(0x38,False,pid);m=k.VirtualAllocEx(h,None,4096,0x3000,4)
    def rd(a,s):
        x=C.create_string_buffer(s);k.ReadProcessMemory(h,a,x,s,None);return x.raw
    c=u.SendMessageW(b,0x418,0,0);pass
    for i in range(c):
        u.SendMessageW(b,0x417,i,m);r=rd(m,32);img,cmd,st,sty=struct.unpack_from("iiBB",r);data,s=struct.unpack_from("QQ",r,16)
        d=rd(data,64);hw,uid,cb,r1,r2=struct.unpack_from("QIIII",d);ic,=struct.unpack_from("Q",d,24)
        txt=rd(s,400).decode("utf-16-le","replace").split("\0")[0] if s else ""
        if not st & 8 and ("--olu" in sys.argv or u.IsWindow(W.HWND(hw))): names.append(txt)
    k.VirtualFreeEx(h,m,0,0x8000);k.CloseHandle(h)
print(json.dumps(names))
