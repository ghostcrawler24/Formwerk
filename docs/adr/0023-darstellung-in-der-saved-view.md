# Darstellung liegt in der Saved View, eine View hat auf allen Branches dieselbe ID

Eine **View** ist das Original, in dem gezeichnet wird. Wie sie aussieht (Ausschnitt, Maßstab, Kombinationen, Stil), steht nicht in ihr, sondern in ihren **Saved Views**. Die Grundriss-View eines Geschosses hat auf allen Branches **dieselbe ID**. Auf welchem **Branch** eine offene View steht, ist **nutzerlokal** und kein Teil des Projekts. Beschlossen am 23.11.2026, gebaut mit M24 ([#577](https://github.com/ghostcrawler24/Formwerk/issues/577), [#578](https://github.com/ghostcrawler24/Formwerk/issues/578), [#579](https://github.com/ghostcrawler24/Formwerk/issues/579), [#585](https://github.com/ghostcrawler24/Formwerk/issues/585)).

## Kontext

Im alten Format stand die Darstellung als `display` in der View. Ein zweiter Plan desselben Geschosses brauchte darum eine zweite View, und Annotationen und View Overrides hingen an der einen oder der anderen. Views entstehen außerdem ohne Zutun des Nutzers: Gäbe jeder Branch seinem Erdgeschoss eine eigene, hätte es nach dem Merge zwei. Und Views verschiedener Branches sind gleichzeitig offen; das betrifft den Bildschirm eines Nutzers, nicht das Gebäude.

## Regeln

1. **View:** `view.json` hält `viewType`, `name` und `storeyRef`, später die Schnittlinie. Annotationen und View Overrides liegen in ihrem Ordner und gelten in allen ihren Saved Views.
2. **Saved View:** hält `viewRef`, `scale`, `region`, `display.style` und je Kombination einen Verweis auf einen Eintrag unter `cad/` oder eigene Werte, nie beides. Ändert man den Eintrag, ändern sich alle Saved Views, die ihn nennen.
3. **Ändern heißt speichern:** Eine Umstellung im Tab gehört zur Sitzung. Ins Projekt kommt sie erst mit *Saved View speichern*, als ein Undo Step.
4. **Grundriss eines Geschosses:** Seine View hat die Standards. Was man dort umstellt, gilt für die Sitzung und lässt sich nicht speichern.
5. **Dieselbe ID:** Ein neues Geschoss bekommt seine View in derselben Änderung, beide mit einer ID nach [ADR 0019](0019-id-system-branch-id-und-main-id.md). Bei älteren Projekten vergibt `main` die IDs, und jeder Branch übernimmt sie für die Geschosse von `main`; nur ein Geschoss, das `main` nicht hat, bekommt eine View mit Branch-ID. Haben zwei Rechner demselben Geschoss zwei Views gegeben, behält der Merge die von `main`.
6. **Branch einer View:** `view-branches.json` im nutzerlokalen Ordner hält je Projektordner und View-ID die Branches der offenen Tabs. Im Projekt hält nur eine Saved View auf einem Layout ihren Branch (M14).

## Considered Options

- **Darstellung in der View:** ein Record weniger, aber zwei Pläne desselben Geschosses hätten getrennte Annotationen.
- **Eine Umstellung sofort speichern:** Jeder Blick mit einem anderen Filter wäre ein Working Change, und ein Plan änderte sich unbemerkt.
- **Jeder Branch vergibt seine View-IDs selbst:** Nach dem Merge hätte ein Geschoss mehrere Grundriss-Views, und Saved Views zeigten auf verschiedene.
- **Branch in `view.json` oder in jeder Saved View:** Das Öffnen eines Tabs wäre ein Working Change und ginge an alle anderen Nutzer.

## Consequences

- Eine neue Einstellung der Darstellung gehört in die Saved View bzw. in eine Kombination, nie in `view.json`. Die Stellen nennt das [Rezept](../agents/neues-werkzeug.md#darstellung-und-views).
- Eine neue Art von View (M25) ist ein weiterer `viewType` und nutzt dieselben Saved Views, View Overrides und Annotationen.
- Weil die ID auf allen Branches dieselbe ist, gelten die Wahl der Sitzung und `view-branches.json` nach einem Branch-Wechsel weiter. Eine View, die erst auf einem Branch entstand, bekommt in `main` ihre Main ID; beides zieht dann mit um.
- Wer den Rechner wechselt, nimmt die Wahl der Branches nicht mit.
