# RustCraft traffic

Share https://rustcraft.breadsticklabs.com/?utm_source=reddit to attribute the landing request even when the Reddit client omits the referrer. Open the Cloudflare D1 console for `rustcraft-traffic` and run

```sql
SELECT day, page, source, views FROM traffic ORDER BY day DESC, views DESC;
```

Counts are daily (UTC) requests for the home and play pages. Refreshes count. Known preview agents are filtered, but other bots can count. Each page is attributed independently. These totals cannot identify unique visitors, completed downloads or game starts.

The production table already exists. From the site directory, initialize a local copy with `npx wrangler d1 execute TRAFFIC --local --file=traffic.sql`. Keep the custom domain attached to the rustcraft Worker and deploy with Wrangler to retain both bindings.
