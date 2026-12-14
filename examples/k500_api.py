"""KBestboard 1.2 local Windows API client; Python standard library only.

Use from a long-running process. Permissions belong to the connecting executable.
An interpreter shares its executable identity with other scripts using it.
"""
import ctypes as c
from ctypes import wintypes as w
import json
import struct
import subprocess
import threading
import time

_k = c.WinDLL("kernel32", use_last_error=True)
_k.CreateFileW.argtypes = [w.LPCWSTR,w.DWORD,w.DWORD,c.c_void_p,w.DWORD,w.DWORD,w.HANDLE]
_k.CreateFileW.restype = w.HANDLE
_k.WaitNamedPipeW.argtypes = [w.LPCWSTR,w.DWORD]
_k.ReadFile.argtypes = [w.HANDLE,c.c_void_p,w.DWORD,c.POINTER(w.DWORD),c.c_void_p]
_k.WriteFile.argtypes = _k.ReadFile.argtypes
_k.CloseHandle.argtypes = [w.HANDLE]

def default_pipe():
    # SID query avoids parsing localized command output.
    a=c.WinDLL("advapi32",use_last_error=True)
    a.OpenProcessToken.argtypes=[w.HANDLE,w.DWORD,c.POINTER(w.HANDLE)]
    a.GetTokenInformation.argtypes=[w.HANDLE,c.c_int,c.c_void_p,w.DWORD,c.POINTER(w.DWORD)]
    a.ConvertSidToStringSidW.argtypes=[c.c_void_p,c.POINTER(w.LPWSTR)]
    _k.GetCurrentProcess.restype=w.HANDLE; _k.LocalFree.argtypes=[c.c_void_p]
    token=w.HANDLE(); size=w.DWORD()
    if not a.OpenProcessToken(_k.GetCurrentProcess(),8,c.byref(token)):raise c.WinError(c.get_last_error())
    try:
        a.GetTokenInformation(token,1,None,0,c.byref(size));buf=c.create_string_buffer(size.value)
        if not a.GetTokenInformation(token,1,buf,size,c.byref(size)):raise c.WinError(c.get_last_error())
        sid=c.cast(buf,c.POINTER(c.c_void_p))[0];text=w.LPWSTR()
        if not a.ConvertSidToStringSidW(sid,c.byref(text)):raise c.WinError(c.get_last_error())
        try:return "K500Studio-"+text.value
        finally:_k.LocalFree(c.cast(text,c.c_void_p))
    finally:_k.CloseHandle(token)

def request(pipe,message):
    path="\\\\.\\pipe\\"+pipe
    deadline=time.monotonic()+3
    while True:
        handle=_k.CreateFileW(path,0xc0000000,0,None,3,0,None)
        if handle!=c.c_void_p(-1).value:break
        error=c.get_last_error()
        if error!=231 or time.monotonic()>deadline:raise c.WinError(error)
        _k.WaitNamedPipeW(path,250)
    def write(data):
        n=w.DWORD();buf=c.create_string_buffer(data)
        if not _k.WriteFile(handle,buf,len(data),c.byref(n),None) or n.value!=len(data):raise c.WinError(c.get_last_error())
    def read(size):
        data=bytearray()
        while len(data)<size:
            n=w.DWORD();buf=c.create_string_buffer(min(65536,size-len(data)))
            if not _k.ReadFile(handle,buf,len(buf),c.byref(n),None) or not n.value:raise OSError("Incomplete API response")
            data.extend(buf.raw[:n.value])
        return bytes(data)
    try:
        data=json.dumps(message,separators=(",",":"),allow_nan=False).encode("utf8")
        if len(data)>8*1024*1024:raise ValueError("Message too large")
        write(struct.pack("<I",len(data))+data)
        size=struct.unpack("<I",read(4))[0]
        if not 0<size<=8*1024*1024:raise ValueError("Invalid response length")
        response=json.loads(read(size));write(b"\1")
        if not response["ok"]:raise RuntimeError(response["error"])
        return response["result"]
    finally:_k.CloseHandle(handle)

def layer(engine="solid",color=(1,0,0)):
    return dict(name=engine,engine=engine,enabled=True,opacity=1,blend="normal",speed=.65,scale=1,angle=0,palette=[list(color)],color_mode="single",mask=[],reverse=False,seed=1)

def profile(profile_id,name,layers):
    return dict(id=profile_id,name=name,rules=[],scene=dict(name=name,layers=layers,blackout=[]),assignments={},remaps={})

class Client:
    def __init__(self,app_id,name,kind="application",keys=None,pipe=None):
        self.pipe=pipe or default_pipe();self.identity=dict(id=app_id,name=name,kind=kind,keys=keys or [])
        self.session=None;self.error=None;self._stop=threading.Event();self._worker=None
    def authorize(self,timeout=120):
        deadline=time.monotonic()+timeout
        while True:
            response=request(self.pipe,dict(op="api.authorize",**self.identity))
            if response["status"]=="approved":self.session=response["session"];break
            if response["status"]=="denied":raise PermissionError("Access denied; revoke the denial in KBestboard before retrying")
            if time.monotonic()>deadline:raise TimeoutError("Permission still pending")
            time.sleep(.5)
        self._worker=threading.Thread(target=self._heartbeat,daemon=True);self._worker.start();return self
    def _heartbeat(self):
        while not self._stop.wait(1.5):
            try:self.call("heartbeat")
            except Exception as error:self.error=error;self._stop.set()
    def call(self,op,**fields):
        if not self.session:raise RuntimeError("Authorize first")
        return request(self.pipe,dict(op="api."+op,session=self.session,**fields))
    def group(self):return self.call("get")["group"]
    def put(self,value,revision):return self.call("put",profile=value,revision=revision)
    def patch(self,profile_id,patch,revision):return self.call("patch",profile_id=profile_id,patch=patch,revision=revision)
    def activate(self,profile_id,revision):return self.call("activate",profile_id=profile_id,revision=revision)
    def frame(self,colors,blend="normal",opacity=1):return self.call("frame",colors=colors,blend=blend,opacity=opacity)
    def close(self):
        self._stop.set()
        if self._worker:self._worker.join(timeout=4)
        if self.session:
            try:self.call("close")
            finally:self.session=None
    def __enter__(self):return self.authorize()
    def __exit__(self,*args):self.close()

if __name__=="__main__":
    with Client("example.studio","Ejemplo de API K500") as api:
        g=api.group();p=profile("example.studio.red","Rojo",[layer()]);r=api.put(p,g["revision"])
        api.activate(p["id"],r["revision"])
        print("Rojo activo durante 10 segundos. Ctrl+C para terminar.")
        time.sleep(10)
