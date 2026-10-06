# Einstellungen (CAD-Attribute)

**Stand:** Beschlossen, nicht gebaut

- **Was:** Layer, Materialien, Aufbauten (mehrschichtige Bauteile), Stifte, Schraffuren, Profile, Einheiten.
- **Gespeichert** gruppiert pro Art: `cad/layers.json`, `cad/materials.json`, `cad/assemblies.json` usw. Jeder Eintrag hat eine eigene ID, und die Bauteile verweisen darauf (`materialRef`, `assemblyRef`).
- **Prototyp:** Den `cad/`-Ordner gibt es noch nicht, und Verweise werden nicht aufgelöst.

Quellen: ADR [0011](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0011-mvp-stores-cad-attributes-in-grouped-project-records.md) · Leere Stubs: [`dokumentation/cadagent/settings/`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/dokumentation/cadagent/settings/)
