import sys, time, re, urllib.request
url, tok = sys.argv[1], open(sys.argv[2]).read().strip()
t0 = time.time()
r = urllib.request.urlopen(urllib.request.Request(url, headers={"x-prerender-revalidate": tok}))
print(f"headers_after_ms={int((time.time()-t0)*1000)} x-vercel-cache={r.headers.get('x-vercel-cache')} te={r.headers.get('transfer-encoding')} cl={r.headers.get('content-length')}")
while True:
    b = r.fp.read1(65536)
    if not b: break
    for m in re.finditer(rb"chunk (\d+) sent_at_ms=(\d+)", b):
        print(f"chunk {m[1].decode()} recv_after_ms={int((time.time()-t0)*1000)}")
