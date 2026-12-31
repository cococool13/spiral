# Hosting the picture groups

Set up on 30 December 2026: bucket `spiral-pictures`, at `https://pictures.spiralcc.tech` (`PICTURES` in
`engine/groups.blood`). `upload.py` sends what a shelf needs. Run it before that shelf ships.
Prices and rules were read the same day.

## What is there

1. **An R2 bucket**, Standard storage, holding only the group files and `NOTICE.txt` from `pack.py`'s GROUPS folder.
2. **A domain of its own on it**, such as `pictures.spiralcc.tech`. The `r2.dev` address has no cache. Leave `r2.dev` off.
3. **`Content-Type` set on each file at upload.** Groups: `application/octet-stream`. `NOTICE.txt`: `text/plain`.
4. **One cache rule** for that host, all but `NOTICE.txt`: kept for a year at the edge and in the app, errors not
   kept. It is needed because Cloudflare caches by file ending and groups have none.
5. **Smart Tiered Cache** on, so one data centre near the bucket answers for the rest.
6. **No Worker, no Logpush, no analytics script.** Check with `curl` that no bot challenge or cookie comes back.
   The app has no cookie jar, and a challenge would count as a damaged file.
7. Settings (`prefs/settings_view.blood`) and `collection/app/privacy/page.tsx` name the host. Put a new one there too.

8. **`stock-<sha256>.tgz`**, what the app ships besides its code. `stock.sh` makes and sends it, and `stock.sha256` in git
   says which one a build takes.

**Order:** upload new groups first (`upload.py`), then `stock.sh`, then commit `stock.sha256` and ship. Never change or delete a group, because
older apps still ask for it. The exception is a picture that has to go: delete its file, purge its address from the
cache, delete it here and pack again. Older apps then get that picture from its own source.

## What it costs a month

Eight pictures to a group. A copy averages about 23 KB; the table allows 30 KB. A person makes 30 new searches a month
and looks far into each, 11 groups a search, 330 reads. That is a guess, and a high one.

| Pictures | Groups | Stored | 1,000 people | 100,000 people, no cache at all | 100,000, nine in ten from cache |
| --- | --- | --- | --- | --- | --- |
| 25,000 | 3,125 | 0.75 GB | $0 | $8.28 | $0 |
| 250,000 | 31,250 | 7.5 GB | $0 | $8.28 | $0 |
| 1,000,000 | 125,000 | 30 GB | $0.37 | $8.65 | $0.37 |

- Prices: $0.0185 a GB a month, $0.36 a million reads, $4.50 a million writes, no charge for traffic. Free each month:
  10 GB, 10 million reads, 1 million writes. Usage is rounded up. An older subscription pays $0.015 a GB until 15 March 2027.
- The free amounts belong to the whole account. If other projects have used them up, the worst case is $12.43.
- At a million pictures, $10 is reached at about 36 million reads that miss the cache, or 26 million without the free amounts.
- R2 has no hard spending stop that I found. Set a billing alert.
- Filling the bucket at a million pictures takes 125,000 writes, inside the free million.

Workers static assets would also be free to serve, but allow 20,000 files on the free plan and 100,000 on the paid one,
and every deploy carries them all. That suits the first catalog and not the last.

**The shelf is the real limit.** It takes about 335 bytes a picture: 84 MB at 250,000 and 335 MB at a million. It ships
inside the app today and cannot at that size.

Sources: [R2 prices](https://developers.cloudflare.com/r2/pricing/),
[public buckets](https://developers.cloudflare.com/r2/buckets/public-buckets/),
[what is cached](https://developers.cloudflare.com/cache/concepts/default-cache-behavior/),
[Workers limits](https://developers.cloudflare.com/workers/platform/limits/).

## Licences

Serving these copies fits CC BY and CC BY-SA, on my reading of the licences. It is not legal advice.

- **Sharing and shrinking are allowed.** Every version grants copying and distribution, and the changes another format needs.
- **Credit travels with the copy.** Each group starts with title, maker, licence, licence address and the picture's own page. Versions 2.0
  and 3.0 want the licence's address with every copy, so a notice beside the files alone would not do.
- **The change is stated.** `NOTICE.txt` says the copies were made smaller and saved as WebP. Version 4.0 asks for that.
- **Share-alike holds either way.** The copies stay under the picture's own licence, even if someone calls a small copy an
  adaptation. A group is a collection, so its other pictures are not affected.
- **No added terms or locks.** Files are open and not encrypted, and the notice claims no rights and no endorsement.

`NOTICE.txt` is written by `groups.py`. It goes beside the groups on the host, and in the app's `Resources/catalog/first`.
