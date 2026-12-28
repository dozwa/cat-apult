# sta-stats

Rechenkern von SetpointCatapult. Portiert aus `helper.py` des früheren DMAIC-Notebooks und dagegen geprüft.

`cargo test -p sta-stats` vergleicht 16 Messreihen, 4 Messsystemanalysen und 12 Modelle mit statsmodels und SciPy: relativ 1e-8, beim Shapiro-Wilk-Test W 1e-7 und p 1e-5. Die Referenz erzeugt `tools/reference.py`.

## Bewusst anders als das Notebook

| Thema | Notebook | Hier |
| --- | --- | --- |
| Vorhersagebereich | weitet ihn um die Messstreuung, obwohl sie schon in den Versuchswerten steckt | ohne Zuschlag |
| Optimum | Optimierer über alle Faktoren | Gruppe legt Faktoren fest, `Model::solve` löst nach dem letzten auf, nur im getesteten Bereich |
| Teilplan | vermengte Effekte werden still auf mehrere Terme verteilt | nicht trennbare Effekte fehlen im Modell und stehen in `inseparable` |
| Mittelpunkte bei Faktoren mit nur zwei Stufen | immer auf der tiefen Stufe | reihum auf allen Stufen |
| Blöcke | nur im Plan | auch als Term im Modell |
| Ausdünnen bis zum Mittelwert | der letzte unbedeutende Term bleibt stehen, obwohl das Protokoll ihn als entfernt meldet | nur der Mittelwert bleibt |
| Regelkarte | nur Eingriffsgrenzen | zusätzlich acht Werte in Folge auf einer Seite der Mitte |
| VIF | ohne Achsenabschnitt | mit Achsenabschnitt; bei vollständigen Plänen gleich |

Vier Fehler des Notebooks wurden im Dezember 2026 in beiden Fassungen behoben: Messfehler als Personeneinfluss bei einer Messung je Person und Wurf, Optimierung außerhalb des getesteten Bereichs, Viertelplan mit vier Faktoren, zu enger Vergleich des Mittelwerts der Bestätigungswürfe.
