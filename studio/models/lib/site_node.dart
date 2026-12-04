/// What a node of the Sites map is: the site on screen, a broker above or
/// below, an output its data leaves by (ADR 0056), a connection that waits
/// in quarantine, a device of an external link, a site relayed below.
enum SiteNode { self, upstream, output, downstream, waiting, device, relayed }
