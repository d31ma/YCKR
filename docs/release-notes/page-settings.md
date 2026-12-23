# New page settings in the manifest

All members are optional. A manifest without them gives the same result as before.

```json
{
  "tac": {
    "origin": "https://example.com",
    "imageHosts": ["images.example.com", "*.example.org"],
    "viewportFit": "cover",
    "nativeViews": { "enabled": false },
    "metadata": {
      "defaults": { "author": "Ada", "keywords": ["maps", "routes"] },
      "routes": {
        "/about": { "languages": { "fr": "/fr/about", "x-default": "/about" } }
      }
    }
  }
}
```

- `imageHosts` lists the other hosts that pages may show `https` pictures from: at most 64 host names without scheme
  or port.
- `viewportFit` is `auto`, `contain` or `cover`.
- `nativeViews.enabled` turns native views on or off. The page tool decides what a missing member means.
- `keywords` and `author` belong to the page head. A route without its own keywords uses the keywords of `defaults`.
- `languages` maps a language tag to the address of the same page in that language. It belongs to a route, not to
  `defaults`. An address that starts with `/` gets the origin of the site.

## For code that uses YCKR

- YCKR reads and checks these members. The page tool writes them into the page.
- `SiteSettings` has the new fields `image_hosts`, `viewport_fit` and `native_views`. `PageMetadata` has the new fields
  `keywords`, `author` and `languages`. Code that builds these values itself needs the new fields.
- `ContentSecurityPolicy::server_allowing_images(connect, images)` takes `site.image_hosts.sources()`.
  `ContentSecurityPolicy::server(connect)` is the same as before.
- `ViewportFit::content()` gives the whole text of the viewport tag.
- `TacMember::FRAMEWORK_MEMBERS` has three more names. A target support table needs an entry for each.
