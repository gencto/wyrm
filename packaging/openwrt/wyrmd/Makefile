# OpenWrt package `wyrmd`: the WYRM broker as a prebuilt binary (ADR 0051 §1).
#
# Nothing is compiled here. CI builds one static `aarch64-unknown-linux-gnu` binary
# (glibc linked in, ADR 0055) and packs it once per package architecture of the boards,
# with the notice of that glibc, which packaging/licenses/glibc-notice.sh writes on the
# host that built the binary:
#
#   make package/wyrmd/compile WYRMD_BIN=/path/to/wyrmd WYRMD_VERSION=0.9.0 \
#     WYRMD_LICENSES=/path/to/notice-dir
#
# See ../README.md for what the files do.

include $(TOPDIR)/rules.mk

PKG_NAME:=wyrmd
PKG_VERSION:=$(if $(WYRMD_VERSION),$(WYRMD_VERSION),0.4.3)
PKG_RELEASE:=1
# the broker carries glibc, linked in statically (ADR 0055)
PKG_LICENSE:=Apache-2.0 LGPL-2.1-or-later
PKG_MAINTAINER:=WYRM <https://github.com/gencto/wyrm>

# a static binary that is stripped where it is built: OpenWrt's strip leaves it alone
STRIP:=:
RSTRIP:=:

include $(INCLUDE_DIR)/package.mk

# USERID: the broker's user and group. 787 is this package's own choice among the fixed
# ids below 65536 (from there OpenWrt hands out ids itself); OpenWrt keeps no registry for
# packages outside its feeds. It is free in the pinned release and its feeds
# (packaging/images/README.md, "The broker's user"). A board image takes this package as
# files, so there files/etc/uci-defaults/80-wyrm-user makes the user.
#
# `wyr image base` reads the section Package/wyrmd/install below, line by line, and stages
# an image's files from it with the modes it states: keep each line as `$(INSTALL_DIR)
# $(1)/<dir>…` or `$(INSTALL_BIN|INSTALL_DATA|INSTALL_CONF) <source> $(1)/<place>`, where
# a source is `./files/<path>`, `$(WYRMD_BIN)` or `$(WYRMD_LICENSES)/<name>`.
define Package/wyrmd
  SECTION:=net
  CATEGORY:=Network
  TITLE:=WYRM broker
  URL:=https://wyrm.gencto.uk
  DEPENDS:=+jsonfilter +sfdisk +partx-utils +e2fsprogs +tune2fs +blkid +kmod-fs-ext4
  USERID:=wyrm=787:wyrm=787
endef

define Package/wyrmd/description
  The WYRM broker with its procd service, the first boot of a board image (the
  configuration of the image's config region) and the role of a plain host.
endef

define Package/wyrmd/conffiles
/etc/wyrm/wyrmd.json5
endef

define Build/Prepare
	@[ -f "$(WYRMD_BIN)" ] || { \
		echo "wyrmd: set WYRMD_BIN to the built binary (static aarch64-unknown-linux-gnu)" >&2; \
		exit 1; \
	}
	@[ -s "$(WYRMD_LICENSES)/NOTICE-glibc.txt" ] && [ -s "$(WYRMD_LICENSES)/LGPL-2.1.txt" ] && \
		[ -s "$(WYRMD_LICENSES)/glibc-copyright.txt" ] || { \
		echo "wyrmd: set WYRMD_LICENSES to the notice of the binary's glibc (packaging/licenses/glibc-notice.sh)" >&2; \
		exit 1; \
	}
endef

define Build/Configure
endef

define Build/Compile
endef

define Package/wyrmd/install
	$(INSTALL_DIR) $(1)/usr/bin $(1)/usr/libexec/wyrm $(1)/usr/share/wyrm/seed
	$(INSTALL_DIR) $(1)/etc/init.d $(1)/etc/uci-defaults $(1)/etc/wyrm
	$(INSTALL_DIR) $(1)/etc/hotplug.d/ntp $(1)/lib/upgrade/keep.d $(1)/srv/wyrm
	$(INSTALL_DIR) $(1)/usr/share/licenses/wyrmd
	$(INSTALL_BIN) $(WYRMD_BIN) $(1)/usr/bin/wyrmd
	$(INSTALL_DATA) $(WYRMD_LICENSES)/NOTICE-glibc.txt $(1)/usr/share/licenses/wyrmd/
	$(INSTALL_DATA) $(WYRMD_LICENSES)/LGPL-2.1.txt $(1)/usr/share/licenses/wyrmd/
	$(INSTALL_DATA) $(WYRMD_LICENSES)/glibc-copyright.txt $(1)/usr/share/licenses/wyrmd/
	$(INSTALL_BIN) ./files/usr/libexec/wyrm/first-boot.sh $(1)/usr/libexec/wyrm/
	$(INSTALL_BIN) ./files/usr/libexec/wyrm/run.sh $(1)/usr/libexec/wyrm/
	$(INSTALL_BIN) ./files/usr/libexec/wyrm/data-part.sh $(1)/usr/libexec/wyrm/
	$(INSTALL_BIN) ./files/usr/libexec/wyrm/disk.sh $(1)/usr/libexec/wyrm/
	$(INSTALL_BIN) ./files/usr/libexec/wyrm/site.sh $(1)/usr/libexec/wyrm/
	$(INSTALL_BIN) ./files/etc/init.d/wyrmd $(1)/etc/init.d/
	$(INSTALL_BIN) ./files/etc/uci-defaults/80-wyrm-user $(1)/etc/uci-defaults/
	$(INSTALL_BIN) ./files/etc/uci-defaults/90-wyrm-host $(1)/etc/uci-defaults/
	$(INSTALL_DATA) ./files/etc/hotplug.d/ntp/20-wyrm-time $(1)/etc/hotplug.d/ntp/
	$(INSTALL_DATA) ./files/lib/upgrade/keep.d/wyrm $(1)/lib/upgrade/keep.d/
	$(INSTALL_CONF) ./files/etc/wyrm/wyrmd.json5 $(1)/etc/wyrm/
endef

$(eval $(call BuildPackage,wyrmd))
