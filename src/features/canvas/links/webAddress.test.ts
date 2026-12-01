import { describe, expect, it } from "vitest";
import { displayHost, droppedAddress, parseWebAddress } from "./webAddress";

// Mêmes cas que `web_addresses` dans `crates/nuvora-core/tests/core_tests.rs`
describe("parseWebAddress", () => {
  it("reconnaît les adresses comme Rust", () => {
    expect(parseWebAddress("https://apple.com/fr")?.href).toBe("https://apple.com/fr");
    expect(parseWebAddress("  apple.com ")?.href).toBe("https://apple.com");
    expect(parseWebAddress("www.exemple.fr/page?x=1")?.host).toBe("www.exemple.fr");
    // « exemple.fr: » se lit comme un schéma (comme `URL(string:)` en Swift) : refusé, sans `https://`
    expect(parseWebAddress("exemple.fr:8080/x")).toBeNull();
    expect(parseWebAddress("http://exemple.fr:8080/x")?.host).toBe("exemple.fr");
    for (const text of ["bonjour", "deux mots.fr", "ftp://exemple.fr", "mailto:a@b.fr", "exemple.", ".fr", "", "https://"])
      expect(parseWebAddress(text)).toBeNull();
    expect(displayHost("https://www.apple.com/x")).toBe("apple.com");
  });

  it("lit une adresse glissée depuis une autre app", () => {
    expect(droppedAddress("# commentaire\nhttps://a.fr/x\nhttps://b.fr", "Un titre")?.href).toBe("https://a.fr/x");
    expect(droppedAddress("", " exemple.fr ")?.href).toBe("https://exemple.fr");
    expect(droppedAddress("", "du texte")).toBeNull();
  });
});
