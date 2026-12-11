#!/usr/bin/env bash
# Writes the Sparkle appcast (the newest macOS version) to stdout.
#   scripts/appcast.sh VERSION BUILD "SIGNATURE_ATTRS"
# SIGNATURE_ATTRS is what Sparkle's sign_update prints for the zip:
#   sparkle:edSignature="..." length="..."
# The feed lives at releases/latest/download/appcast.xml (SUFeedURL).
set -euo pipefail
V=$1 BUILD=$2 SIG=$3
REPO=https://github.com/DmytroSolianyk/klavko
[[ "$SIG" =~ ^sparkle:edSignature=\"[A-Za-z0-9+/=]+\"\ length=\"[0-9]+\"$ ]] ||
  { echo "unexpected signature: $SIG" >&2; exit 1; }
MIN=$(/usr/libexec/PlistBuddy -c "Print :LSMinimumSystemVersion" macos/Resources/Info.plist)
cat <<XML
<?xml version="1.0" encoding="utf-8"?>
<rss version="2.0" xmlns:sparkle="http://www.andymatuschak.org/xml-namespaces/sparkle">
  <channel>
    <title>Klavko</title>
    <link>$REPO/releases</link>
    <item>
      <title>Klavko $V</title>
      <link>$REPO/releases/tag/v$V</link>
      <sparkle:releaseNotesLink>$REPO/releases/tag/v$V</sparkle:releaseNotesLink>
      <pubDate>$(LC_ALL=C date -u "+%a, %d %b %Y %H:%M:%S +0000")</pubDate>
      <sparkle:version>$BUILD</sparkle:version>
      <sparkle:shortVersionString>$V</sparkle:shortVersionString>
      <sparkle:minimumSystemVersion>$MIN</sparkle:minimumSystemVersion>
      <enclosure url="$REPO/releases/download/v$V/Klavko-$V-macos.zip" type="application/octet-stream" $SIG/>
    </item>
  </channel>
</rss>
XML
