#!/usr/bin/env python3
"""Resolve a fresh official Microsoft Windows 11 ISO download URL.
Writes the signed URL to the file named by argv[1]; prints only the
file name and product display name (never the signed URL).
Flow mirrors Microsoft's own software-download page (connector API +
ov-df session handshake), as documented by the Fido project.
"""
import http.cookiejar
import json
import re
import sys
import time
import urllib.request
import uuid

UA = ("Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:128.0) "
      "Gecko/20100101 Firefox/128.0")
PAGE = "https://www.microsoft.com/en-us/software-download/windows11"
API = "https://www.microsoft.com/software-download-connector/api"
PROFILE = "606624d44113"
PRODUCT_EDITION_ID = "3321"  # Windows 11 x64 consumer
INSTANCE_ID = "560dc9f3-1aa5-4a2f-b63c-9e18f8d0e175"

cj = http.cookiejar.CookieJar()
opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(cj))


def get(url, referer=None):
    req = urllib.request.Request(
        url, headers={"User-Agent": UA,
                      **({"Referer": referer} if referer else {})})
    with opener.open(req, timeout=90) as r:
        return r.status, r.read().decode("utf-8", "ignore")


def main():
    out_path = sys.argv[1]
    sid = str(uuid.uuid4())
    get(PAGE)
    _, mdt = get(
        "https://ov-df.microsoft.com/mdt.js"
        f"?instanceId={INSTANCE_ID}&pageId=si&session_id={sid}", PAGE)
    ov_url = re.search(r'url:"([^"]+)"', mdt).group(1)
    now_ms = int(time.time() * 1000)
    get(f"{ov_url}&mdt={now_ms}&rticks={now_ms}", PAGE)  # fptctx2/MUID
    get(f"https://vlscppe.microsoft.com/tags?org_id=y6jn8c31&session_id={sid}",
        PAGE)
    _, body = get(
        f"{API}/getskuinformationbyproductedition?profile={PROFILE}"
        f"&ProductEditionId={PRODUCT_EDITION_ID}&SKU=undefined"
        f"&friendlyFileName=undefined&Locale=en-US&sessionID={sid}", PAGE)
    skus = json.loads(body).get("Skus", [])
    english = [s for s in skus if s.get("Language") == "English"]
    if not english:
        raise SystemExit(f"No English SKU in connector response: {body[:300]}")
    sku = english[0]
    print(f"Product: {sku.get('ProductDisplayName')}  SKU: {sku['Id']}")
    get(PAGE)  # refresh short-lived CAS_PROGRAM cookie
    _, body = get(
        f"{API}/GetProductDownloadLinksBySku?profile={PROFILE}"
        f"&productEditionId=undefined&SKU={sku['Id']}"
        f"&friendlyFileName=undefined&Locale=en-US&sessionID={sid}", PAGE)
    data = json.loads(body)
    options = data.get("ProductDownloadOptions") or []
    if not options:
        raise SystemExit(f"No download options (Sentinel?): {body[:300]}")
    uri = options[0]["Uri"]
    fname = uri.split("/")[-1].split("?")[0]
    print(f"ISO file: {fname}")
    print(f"Link expires: {data.get('DownloadExpirationDatetime')}")
    with open(out_path, "w", encoding="utf-8") as f:
        f.write(uri)


if __name__ == "__main__":
    main()
