#!/bin/sh
# purge.sh <tag>  -> REST invalidate-by-tags on the probe project (production).
# Needs ./auth.hdr containing one line: "Authorization: Bearer <vercel token>" (not committed).
S=$(dirname "$0")
curl -s -w ' http=%{http_code}\n' -X POST -H @"$S/auth.hdr" -H 'content-type: application/json' \
  "https://api.vercel.com/v1/edge-cache/invalidate-by-tags?projectIdOrName=next-rs-isr-probe&teamId=team_LoYkKWfRUv1Ew2Wk9BMubssb" \
  -d "{\"tags\":[\"$1\"],\"target\":\"production\"}"
