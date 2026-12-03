import sys, time, re, urllib.request
url = sys.argv[1]
t0 = time.time()
r = urllib.request.urlopen(urllib.request.Request(url, headers={"user-agent": "isr-probe"}))
print(f"headers_after_ms={int((time.time()-t0)*1000)} status={r.status} x-vercel-cache={r.headers.get('x-vercel-cache')} te={r.headers.get('transfer-encoding')} cl={r.headers.get('content-length')}")
buf = b""
while True:
    b = r.fp.read1(65536) if hasattr(r.fp, "read1") else r.read(1)
    if not b: break
    now = time.time(); buf += b
    for m in re.finditer(rb"chunk (\d+) sent_at_ms=(\d+)", b):
        print(f"chunk {m[1].decode()} recv_after_ms={int((now-t0)*1000)} sent_ms={m[2].decode()}")
print(f"done_after_ms={int((time.time()-t0)*1000)} bytes={len(buf)}")
