#import "@tola/address:0.0.0": join-route, output-of
#import "@tola/source:0.0.0": all-sources
#import "@tola/sitemap:0.0.0": sitemap

#let pages = all-sources()
#let output(source) = output-of(join-route(source.route-segments))
#for source in pages {
  document(output(source), format: "html")[#include source.file]
}
#sitemap(targets: pages.map(output))
