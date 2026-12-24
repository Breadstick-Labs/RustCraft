// Link preview clients read the initial response, including when JS is disabled.
const home = {
  title: 'RustCraft · Solo and multiplayer voxel survival',
  headline: 'RustCraft · Build together and survive the night',
  description: 'Build a cabin, explore deep mines and survive the night with friends. Play RustCraft in your browser or download it for Windows, macOS and Linux.',
  image: 'ridge-150-v4',
  alt: 'Two RustCraft explorers face the sunrise on a grassy ridge between red and yellow flowers.',
}
const play = {
  title: 'Play RustCraft in your browser · WebGPU',
  headline: 'Play RustCraft in your browser',
  description: 'Start a RustCraft world in a WebGPU browser. Build with touch controls or a mouse and keyboard, save locally or join a private server.',
  image: 'porch-150-v4',
  alt: 'Two RustCraft players stand on a stone path outside a timber cabin with a flower garden.',
}

function escapeHTML(value) {
  return value.replaceAll('&', '&amp;').replaceAll('"', '&quot;').replaceAll('<', '&lt;')
}

export function metadata({ version, playable, github, site = 'https://rustcraft.breadsticklabs.com' }) {
  const { origin } = new URL(site)
  if (!/^https:\/\/[a-z0-9.-]+$/.test(origin) || (site !== origin && site !== origin + '/')) {
    throw Error('RUSTCRAFT_SITE_URL must be a public HTTPS origin without a path')
  }
  const root = origin + '/'
  const urls = playable ? [root, root + 'play/'] : [root]
  const platforms = ['Windows', 'macOS', 'Linux']
  if (playable) platforms.push('Web browser')
  const game = {
    '@type': 'VideoGame',
    '@id': root + '#rustcraft',
    name: 'RustCraft',
    url: root,
    sameAs: github,
    publisher: { '@type': 'Organization', name: 'Breadstick Labs' },
    applicationCategory: 'GameApplication',
    softwareVersion: version,
    gamePlatform: platforms,
    playMode: ['https://schema.org/SinglePlayer', 'https://schema.org/MultiPlayer'],
    genre: ['Survival', 'Sandbox'],
    ...(playable && { potentialAction: { '@type': 'PlayAction', target: root + 'play/' } }),
  }

  function head(page, url) {
    const { title, headline, description, alt } = page
    const image = root + 'share/rustcraft-' + page.image + '.jpg'
    const graph = {
      '@context': 'https://schema.org',
      '@type': 'WebPage',
      name: title, url, description, inLanguage: 'en',
      isPartOf: { '@type': 'WebSite', name: 'RustCraft', url: root },
      primaryImageOfPage: { '@type': 'ImageObject', url: image, width: 1200, height: 630, caption: alt },
      mainEntity: { ...game, image, description },
    }

    return `<title>${escapeHTML(title)}</title>
  <meta name="description" content="${escapeHTML(description)}">
  <meta name="robots" content="index,follow,max-image-preview:large">
  <link rel="canonical" href="${url}">
  <link rel="icon" type="image/png" sizes="192x192" href="/icon.png">
  <link rel="apple-touch-icon" href="/icon.png">
  <meta property="og:type" content="website">
  <meta property="og:site_name" content="RustCraft">
  <meta property="og:locale" content="en_US">
  <meta property="og:url" content="${url}">
  <meta property="og:title" content="${escapeHTML(headline)}">
  <meta property="og:description" content="${escapeHTML(description)}">
  <meta property="og:image" content="${image}">
  <meta property="og:image:secure_url" content="${image}">
  <meta property="og:image:type" content="image/jpeg">
  <meta property="og:image:width" content="1200">
  <meta property="og:image:height" content="630">
  <meta property="og:image:alt" content="${escapeHTML(alt)}">
  <meta name="twitter:card" content="summary_large_image">
  <meta name="twitter:title" content="${escapeHTML(headline)}">
  <meta name="twitter:description" content="${escapeHTML(description)}">
  <meta name="twitter:image" content="${image}">
  <meta name="twitter:image:alt" content="${escapeHTML(alt)}">
  <script type="application/ld+json">${JSON.stringify(graph).replaceAll('<', '\\u003c')}</script>`
  }

  return {
    home: head(playable ? home : {
      ...home,
      description: 'Build a cabin, explore deep mines and survive the night with friends. Download RustCraft for Windows, macOS and Linux.',
    }, root),
    play: playable ? head(play, root + 'play/') : null,
    robots: `User-agent: *\nAllow: /\n\nSitemap: ${root}sitemap.xml\n`,
    sitemap: `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${urls.map(url => '  <url><loc>' + url + '</loc></url>').join('\n')}
</urlset>
`,
  }
}
