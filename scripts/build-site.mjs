// Builds the website into the given folder: one static page per language
// (English at the root), each with its own title and description, plus
// sitemap.xml. Usage: node scripts/build-site.mjs public
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import T from "../site/translations.mjs";

const SITE = "https://faderust.schmidhome.eu/";
const LANGS = ["en", "de", "fr", "es", "it", "nl", "pl"];
const LOCALES = { en: "en_US", de: "de_DE", fr: "fr_FR", es: "es_ES", it: "it_IT", nl: "nl_NL", pl: "pl_PL" };
const ASSETS = ["logo.svg", "screenshot.png", "social-preview.png", "matrix.png", "design.png", "designs.png", "demo.gif"];

const out = process.argv[2] ?? "public";
const source = readFileSync("site/index.html", "utf8");
const address = (lang) => SITE + (lang === "en" ? "" : `${lang}/`);
const attr = (text) => text.replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;");
// Tags go first, then any bracket left over, so no half tag can remain.
const plain = (html) => html.replace(/<[^>]*>/g, "").replace(/[<>]/g, "");

const alternates = [...LANGS.map((l) => [l, address(l)]), ["x-default", SITE]];

function page(lang) {
  const strings = T[lang];
  const need = (key) => {
    if (strings[key] == null) throw new Error(`${lang}: no translation for "${key}"`);
    return strings[key];
  };
  let html = source;
  // German is the language of the source; only the meta texts are separate.
  if (lang !== "de") {
    html = html.replace(/<(\w+)([^>]*? data-i18n="(\w+)"[^>]*)>[\s\S]*?<\/\1>/g,
      (_, tag, attrs, key) => `<${tag}${attrs}>${need(key)}</${tag}>`);
    html = html.replace(/data-alt="(\w+)" alt="[^"]*"/g, (_, key) => `alt="${attr(need(key))}"`);
  }
  html = html.replace(/ data-alt="\w+"/g, "").replace(/ data-i18n="\w+"/g, "");
  html = html.replace('<span id="appnote" style="color:var(--muted)"></span>',
    () => `<span style="color:var(--muted)">${need("app_note")}</span>`);

  const faq = [...html.matchAll(/<h3>([^<]*\?[^<]*)<\/h3><p>([\s\S]*?)<\/p>/g)];
  if (faq.length === 0) throw new Error(`${lang}: no FAQ found`);
  const data = [
    {
      "@context": "https://schema.org", "@type": "SoftwareApplication", name: "Faderust",
      applicationCategory: "MultimediaApplication", operatingSystem: "Windows 10, Windows 11",
      description: need("meta_desc"), url: address(lang), inLanguage: lang,
      screenshot: `${SITE}assets/screenshot.png`, image: `${SITE}assets/social-preview.png`,
      author: { "@type": "Person", name: "Niklas970", url: "https://github.com/Niklas970" },
      downloadUrl: "https://github.com/Niklas970/faderust/releases/latest",
      license: "https://opensource.org/licenses/MIT", isAccessibleForFree: true,
      offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
      sameAs: "https://github.com/Niklas970/faderust",
    },
    {
      "@context": "https://schema.org", "@type": "FAQPage", inLanguage: lang,
      mainEntity: faq.map(([, q, a]) => ({ "@type": "Question", name: q, acceptedAnswer: { "@type": "Answer", text: plain(a) } })),
    },
  ];
  const title = attr(need("meta_title"));
  const description = attr(need("meta_desc"));
  const image = `${SITE}assets/social-preview.png`;
  const head = [
    `<title>${title}</title>`,
    `<meta name="description" content="${description}">`,
    `<link rel="canonical" href="${address(lang)}">`,
    ...alternates.map(([l, url]) => `<link rel="alternate" hreflang="${l}" href="${url}">`),
    `<meta property="og:type" content="website">`,
    `<meta property="og:site_name" content="Faderust">`,
    `<meta property="og:locale" content="${LOCALES[lang]}">`,
    `<meta property="og:url" content="${address(lang)}">`,
    `<meta property="og:title" content="${title}">`,
    `<meta property="og:description" content="${description}">`,
    `<meta property="og:image" content="${image}">`,
    `<meta name="twitter:card" content="summary_large_image">`,
    `<meta name="twitter:image" content="${image}">`,
    ...data.map((d) => `<script type="application/ld+json">${JSON.stringify(d).replace(/</g, "\\u003c")}</script>`),
  ].join("\n");
  html = html.replace("<!--head-->", () => head).replace('<html lang="de">', `<html lang="${lang}">`);
  if (lang !== "en") html = html.replace(/(src|href)="assets\//g, '$1="../assets/');
  return html;
}

mkdirSync(join(out, "assets"), { recursive: true });
for (const file of ASSETS) copyFileSync(join("assets", file), join(out, "assets", file));
copyFileSync("site/robots.txt", join(out, "robots.txt"));
for (const lang of LANGS) {
  const dir = lang === "en" ? out : join(out, lang);
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "index.html"), page(lang));
}

const today = new Date().toISOString().slice(0, 10);
const links = alternates.map(([l, url]) => `    <xhtml:link rel="alternate" hreflang="${l}" href="${url}"/>`).join("\n");
writeFileSync(join(out, "sitemap.xml"), `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">
${LANGS.map((l) => `  <url>\n    <loc>${address(l)}</loc>\n    <lastmod>${today}</lastmod>\n${links}\n  </url>`).join("\n")}
</urlset>
`);
