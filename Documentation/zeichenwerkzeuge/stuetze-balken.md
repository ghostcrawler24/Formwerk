# Stütze (`column`) und Balken (`beam`)

**Rolle:** Block · **Stand:** nicht im Kernel · **Später:** nicht im MVP (beschlossen am 13.10.2026, bisher Priorität 2)

Die Beschreibung bleibt für die Zeit nach dem MVP stehen. Der Kernel kennt beide Arten seit M5.3 ([#546](https://github.com/ghostcrawler24/Formwerk/issues/546)) nicht mehr: Ein Record mit `type` `column` oder `beam` wird wie jede unbekannte Art gemeldet, eine Migration gibt es nicht.

- Beide sind **eigene Typen** und keine beschrifteten Grundkörper. Nur so sind Prüfung, Fangen, Mengen und KI-Befehle möglich.
- **Profile:** Stütze rechteckig oder rund, Balken rechteckig. Eigene Profile kommen später.
- Beide haben eine **Profildrehung** `profileRotation` und optional `materialRef` (einen [Baustoff](cad-attribute.md#baustoff)).
- **Stütze:** Ihre Höhe ist entweder fest oder über `topStorey` an das obere Geschoss gekoppelt.
- **Balken:** Seine Achse ist eine **3D-Strecke**, kann also auch geneigt sein (Dachbalken, Rampen). Er hat nur einen `baseStorey`; seine Höhe ergibt sich aus dem Profil.

Quellen: ADR [0075](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0075-mvp-columns-and-beams-are-dedicated-parametric-types.md), [0076](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0076-mvp-columns-and-beams-use-simple-built-in-profiles.md), [0077](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0077-mvp-beams-use-base-storey-reference-with-fixed-profile-depth.md), [0078](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0078-mvp-columns-support-optional-top-storey-reference.md), [0081](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0081-mvp-columns-and-beams-support-direct-material-reference.md)–[0084](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0084-mvp-columns-support-profile-rotation.md)

<!-- read_help geplant: Stütze, Balken, Unterzug -->
