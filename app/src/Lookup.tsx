// Nachschlagen: Erklärungen stehen nur hier, nicht zwischen den Aufgaben. Gekürzt aus dem QM-Methodenhandbuch.

import type { Template } from "./api";

const Part = ({ title, children }: { title: string; children: React.ReactNode }) => <section><h3>{title}</h3>{children}</section>;

const SHORT: Record<string, React.ReactNode> = {
  baseline: (
    <>
      <Part title="Worum es geht">Bevor ihr etwas verbessert, haltet ihr fest, wie gut das Katapult jetzt trifft. Mit dieser Zahl vergleicht ihr am Ende.</Part>
      <Part title="Mittelwert und Streuung">
        <dl>
          <dt>Mittelwert</dt><dd>Wo die Würfe im Schnitt landen. Liegt er neben dem Ziel, stimmt die Einstellung nicht.</dd>
          <dt>Standardabweichung s</dt><dd>Wie weit einzelne Würfe um den Mittelwert schwanken. Die Einstellung allein ändert sie kaum.</dd>
        </dl>
      </Part>
      <Part title="Häufiger Irrtum">Fünf Würfe sind wenig. Kleine Unterschiede können Zufall sein, also vorsichtig deuten.</Part>
    </>
  ),
  trials: (
    <>
      <Part title="Worum es geht">Ihr verstellt zwei Faktoren gleichzeitig nach Plan. So seht ihr, was jeder Faktor bewirkt und ob sie sich gegenseitig beeinflussen.</Part>
      <Part title="Der Plan">Zwei Faktoren mit je zwei Stufen ergeben vier Kombinationen. Jede wird dreimal geworfen: zwölf Würfe.</Part>
      <Part title="Warum die Reihenfolge ausgelost ist">Ein Gummi lässt nach, die Hand wird müde. In sortierter Reihenfolge sähe das wie die Wirkung eines Faktors aus. Deshalb zeigt die App immer nur den nächsten Wurf.</Part>
      <Part title="Warum dreimal">Erst Wiederholungen zeigen, wie viel Unterschied allein durch Streuung entsteht.</Part>
    </>
  ),
  hand_effects: (
    <>
      <Part title="Worum es geht">Wer einmal selbst gerechnet hat, erkennt später, ob die Ausgabe eines Programms stimmen kann.</Part>
      <Part title="So geht es">
        <ol>
          <li>Mittelwert jeder Kombination ausrechnen. Das ergibt vier Zahlen.</li>
          <li>Für einen Faktor die beiden Mittelwerte mit hoher Stufe mitteln, dann die beiden mit tiefer.</li>
          <li>Die Differenz ist der Effekt.</li>
        </ol>
      </Part>
      <Part title="Formeln">
        <p className="formula">Effekt = Mittel(hoch) − Mittel(tief)</p>
      </Part>
      <Part title="Wechselwirkung">
        <p className="formula">(Effekt des einen Faktors bei hoher Stufe des anderen − bei tiefer Stufe) ÷ 2</p>
        Ist sie nahe null, wirken die Faktoren unabhängig voneinander.
      </Part>
      <Part title="Beispiel mit anderen Zahlen">Vier Mittelwerte: beide tief 100, nur A hoch 120, nur B hoch 130, beide hoch 160. Effekt A = 140 − 115 = 25, Effekt B = 145 − 110 = 35, Wechselwirkung = (30 − 20) ÷ 2 = 5.</Part>
    </>
  ),
  model: (
    <>
      <Part title="Worum es geht">Das Modell fasst die zwölf Würfe in einer Gleichung zusammen. Mit ihr lässt sich die Weite für jede Einstellung im getesteten Bereich vorhersagen.</Part>
      <Part title="Begriffe">
        <dl>
          <dt>Effekt</dt><dd>Um wie viel sich die Weite ändert, wenn der Faktor von tief auf hoch geht.</dd>
          <dt>Hebt sich ab</dt><dd>Der Effekt ist größer, als die Streuung allein erklären würde. So einer entstünde ohne echte Wirkung in weniger als 5 von 100 Fällen (p &lt; 0,05). Andernfalls kann er Zufall sein. Das heißt nicht, dass es ihn nicht gibt.</dd>
          <dt>R²</dt><dd>Anteil der Unterschiede zwischen den Würfen, den das Modell erklärt.</dd>
          <dt>Reststreuung</dt><dd>Was übrig bleibt: die Streuung von Wurf zu Wurf.</dd>
        </dl>
      </Part>
      <Part title="Das Diagramm mit zwei Linien">Laufen die Linien parallel, gibt es keine Wechselwirkung. Je stärker sie auseinanderlaufen, desto mehr hängt die Wirkung des einen Faktors vom anderen ab.</Part>
    </>
  ),
  setting: (
    <>
      <Part title="Worum es geht">Ihr sucht eine Einstellung, mit der das Katapult im Mittel die Zielweite trifft.</Part>
      <Part title="So geht es">Legt einen Faktor fest. Für den anderen rechnet die App den passenden Wert aus und rundet ihn auf das, was sich einstellen lässt.</Part>
      <Part title="Viele Wege zum Ziel">Meist treffen mehrere Kombinationen. Wählt eine, die sich leicht einstellen lässt, und haltet Abstand zum Rand des getesteten Bereichs.</Part>
      <Part title="Nur im getesteten Bereich">Außerhalb habt ihr nichts gemessen. Dort kann das Modell falsch sein, ohne dass man es ihm ansieht.</Part>
    </>
  ),
  forecast: (
    <>
      <Part title="Worum es geht">Eine Prognose gehört vor den Test. Sonst lässt sich hinterher jedes Ergebnis passend erklären.</Part>
      <Part title="Die Bereiche">
        <dl>
          <dt>Einzelne Würfe</dt><dd>Hier landet ein neuer Wurf in etwa 95 von 100 Fällen, wenn das Modell stimmt.</dd>
          <dt>Wahrer Mittelwert</dt><dd>So genau kennt ihr den Mittelwert. Der Bereich ist schmaler, weil sich die Streuung herausmittelt.</dd>
        </dl>
      </Part>
      <Part title="Passt der Bereich in die Toleranz?">Ragt der Bereich für einzelne Würfe darüber hinaus, werden manche Würfe danebengehen, auch wenn der Mittelwert stimmt.</Part>
    </>
  ),
  confirmation: (
    <>
      <Part title="Worum es geht">Stimmt das Modell? Das zeigen nur neue Würfe, die nicht in die Rechnung eingegangen sind.</Part>
      <Part title="Worauf es beim Urteil ankommt">Vergleicht den Mittelwert eurer Würfe mit dem Bereich, den das Modell für diesen Mittelwert erwartet. Nicht mit dem Ziel: Ein Modell kann stimmen, obwohl das Ziel verfehlt ist.</Part>
      <Part title="Warum erst verdeckt">Wer die Meinung der anderen kennt, urteilt anders. Deshalb entscheidet jede Person zuerst für sich.</Part>
      <Part title="Wenn es nicht passt">Fragt nach dem, was sich zwischen Versuch und Bestätigung geändert hat: Gummi, Einstellung, Messung.</Part>
    </>
  ),
};

/** Nur im Versuch mit allen fünf Stufen, oder dort anders als in der Kurzübung. */
const FULL: Record<string, React.ReactNode> = {
  measuring_rule: (
    <>
      <Part title="Worum es geht">Misst jede Person etwas anderes, vergleicht ihr am Ende Messweisen statt Würfe.</Part>
      <Part title="Häufiger Irrtum">Gemessen wird, wo der Ball zuerst aufkommt, nicht wo er liegen bleibt. Das Ausrollen hängt vom Boden ab, nicht vom Katapult.</Part>
    </>
  ),
  factors: (
    <>
      <Part title="Worum es geht">Ein Faktor ist eine Einstellung, die ihr absichtlich verstellt. Alle anderen bleiben im ganzen Versuch fest.</Part>
      <Part title="Die fünf Einstellungen">
        <dl>
          <dt>Abzugswinkel</dt><dd>Wie weit ihr den Arm zurückzieht. Bei 180 Grad liegt er waagerecht.</dd>
          <dt>Stoppposition</dt><dd>Wo der Stift den Arm stoppt. 1 früh und steil, 6 spät und flach.</dd>
          <dt>Turmposition</dt><dd>Über welche Bohrung das Gummi läuft. 4 ist oben und spannt am stärksten.</dd>
          <dt>Hakenposition</dt><dd>Wo das Gummi am Arm hängt. 1 liegt am Drehpunkt.</dd>
          <dt>Becherposition</dt><dd>Wo der Ball am Arm sitzt. Haken und Becher teilen sich die Bohrungen, der Becher bleibt außen.</dd>
        </dl>
      </Part>
      <Part title="Gute Wahl">Nehmt den Abzugswinkel immer dazu: Nur er lässt sich fein einstellen, und damit trefft ihr später das Ziel.</Part>
      <Part title="Vorsicht beim Stopp">In der Mitte fliegt der Ball am weitesten, davor und dahinter kürzer. Das kann ein Versuch mit zwei Stufen nicht abbilden. Nehmt höchstens benachbarte Positionen, etwa 2 und 3 oder 3 und 4.</Part>
      <Part title="Wie viele">Drei sind üblich. Jeder weitere verdoppelt die Zahl der Würfe.</Part>
    </>
  ),
  geometry: (
    <>
      <Part title="Worum es geht">Nur wer die Reichweite kennt, wählt ein erreichbares Ziel.</Part>
      <Part title="So geht es">Stellt alles so ein, dass der Ball möglichst kurz fliegt, und werft dreimal. Danach dasselbe für möglichst weit. Nicht jeder Faktor wirkt in dieselbe Richtung: Vielleicht wirft das Katapult mit der hohen Stufe kürzer.</Part>
    </>
  ),
  target: (
    <>
      <Part title="Worum es geht">Ziel und Toleranz sind die Vorgabe des Kunden. An ihnen misst sich am Ende die Fähigkeit.</Part>
      <Part title="Gute Wahl">Ein Ziel im mittleren Teil der Reichweite lässt Luft in beide Richtungen. Vorgesehen sind 300 ± 15 cm, wenn euer Katapult das hergibt.</Part>
    </>
  ),
  start_setting: (
    <>
      <Part title="Worum es geht">Ihr sucht so, wie man es ohne Methode täte: probieren, bis es ungefähr passt.</Part>
      <Part title="Immer nur einen Faktor">So seht ihr, was dieser Faktor bewirkt. Wie zwei zusammenwirken, bleibt dabei verborgen. Das zeigt erst der Versuchsplan.</Part>
    </>
  ),
  test_throws: (
    <>
      <Part title="Worum es geht">Ein Katapult, das jedes Mal woanders hinwirft, lässt sich nicht einstellen. Erst muss es gleichmäßig werfen.</Part>
      <Part title="Variationskoeffizient">
        <p className="formula">Standardabweichung ÷ Mittelwert</p>
        <dl><dt>bis 15 %</dt><dd>gleichmäßig genug</dd><dt>15 bis 30 %</dt><dd>Klemmung und Anschlag prüfen</dd><dt>über 30 %</dt><dd>erst das Katapult verbessern</dd></dl>
      </Part>
      <Part title="Fehlwurf">Kam der Ball nicht regulär auf, tragt keine Null ein, sondern „Fehlwurf“. Eine Null würde jeden Mittelwert verfälschen.</Part>
    </>
  ),
  charter: (
    <>
      <Part title="Worum es geht">Ein halber Bogen Papier, auf den sich alle geeinigt haben. Er schützt davor, dass das Projekt unterwegs wächst.</Part>
      <Part title="Beispiel aus einem anderen Projekt">Problem: Jede vierte Palette steht schief. Ziel: Bis Juni weniger als jede fünfzigste. Umfang: Einstellung der Anlage, nicht ihr Umbau.</Part>
    </>
  ),
  type1: (
    <>
      <Part title="Worum es geht">Alle messen denselben festen Punkt. Was dabei schwankt, kommt nur vom Messen.</Part>
      <Part title="Begriffe">
        <dl>
          <dt>Abweichung vom Bezugswert</dt><dd>Misst jemand immer zu viel oder zu wenig?</dd>
          <dt>Streuung beim Wiederholen</dt><dd>Wie sehr schwankt dieselbe Person?</dd>
        </dl>
      </Part>
      <Part title="Warum verdeckt">Wer den vorigen Wert kennt, liest unbewusst denselben noch einmal ab.</Part>
    </>
  ),
  gage_rr: (
    <>
      <Part title="Worum es geht">Unterscheiden sich zwei Würfe wirklich, oder wurde nur anders gemessen?</Part>
      <Part title="%GRR lesen">
        <dl><dt>unter 10 %</dt><dd>gut</dd><dt>10 bis 30 %</dt><dd>bedingt brauchbar</dd><dt>über 30 %</dt><dd>erst die Messung verbessern</dd></dl>
      </Part>
      <Part title="Wer verursacht die Streuung?">Liegt eine Person im Diagramm durchgehend neben der Mitte, misst sie anders. Streuen alle breit, ist das Messmittel oder die Markierung zu ungenau.</Part>
      <Part title="Was tun?">Messvorschrift noch einmal gemeinsam durchgehen: Von wo bis wo, auf welche Stelle der Markierung, wer hält das Band?</Part>
    </>
  ),
  baseline: (
    <>
      <Part title="Worum es geht">Der Zustand vor der Verbesserung. Ohne ihn könnt ihr am Ende nichts beweisen.</Part>
      <Part title="Lage und Streuung">
        <dl><dt>Lage</dt><dd>Trifft der Mittelwert den Zielbereich? Das ist eine Frage der Einstellung.</dd><dt>Streuung</dt><dd>Hätten fast alle Würfe Platz, wenn die Lage stimmte? Das ist eine Frage des Katapults.</dd></dl>
      </Part>
      <Part title="Normalverteilung">Der Test findet Abweichungen nur bei vielen Würfen. „Nichts spricht dagegen“ ist kein Beweis.</Part>
    </>
  ),
  design: (
    <>
      <Part title="Worum es geht">Ihr verstellt alle Faktoren gleichzeitig nach Plan. Mit denselben Würfen lernt ihr mehr, als wenn ihr einen nach dem anderen verstellt.</Part>
      <Part title="Wiederholungen">Erst sie zeigen, wie viel Unterschied allein durch Streuung entsteht. Drei sind üblich.</Part>
      <Part title="Würfe in der Mitte">Zwei Stufen ergeben immer eine gerade Linie. Ob die Weite dazwischen abknickt, sieht man nur in der Mitte. Hat ein Faktor keine Mitte, steht er dabei abwechselnd tief und hoch.</Part>
      <Part title="Weniger Kombinationen">Spart Würfe, dafür lassen sich manche Effekte nicht mehr trennen. Die App nennt sie.</Part>
    </>
  ),
  trials: (
    <>
      <Part title="Worum es geht">Haltet euch an die Reihenfolge, auch wenn das Umstellen lästig ist.</Part>
      <Part title="Warum ausgelost">Ein Gummi lässt nach, die Hand wird müde. In sortierter Reihenfolge sähe das wie die Wirkung eines Faktors aus.</Part>
      <Part title="Bei jedem Wurf">
        <ol><li>Einstellen, was mit „verstellen“ markiert ist, und alles andere kurz prüfen.</li><li>Werfen, Auftreffpunkt markieren, messen.</li><li>Eintragen, erst dann weiter.</li></ol>
      </Part>
      <Part title="Fehlwurf">Rutscht der Ball ab oder verstellt sich etwas, ist es ein Fehlwurf. Tragt nie eine Null ein.</Part>
    </>
  ),
  model: (
    <>
      <Part title="Worum es geht">Das Modell fasst alle Würfe in einer Gleichung zusammen. Damit lässt sich die Weite für jede Einstellung im getesteten Bereich vorhersagen.</Part>
      <Part title="Begriffe">
        <dl>
          <dt>Effekt</dt><dd>Um wie viel sich die Weite ändert, wenn der Faktor von tief auf hoch geht. Er ist doppelt so groß wie der Koeffizient der Gleichung.</dd>
          <dt>Hebt sich ab</dt><dd>So ein Effekt entstünde ohne echte Wirkung in weniger als 5 von 100 Fällen (p &lt; 0,05).</dd>
          <dt>Entfernt</dt><dd>Was sich nicht abhebt, fliegt aus dem Modell. Ein Faktor bleibt, solange eine Wechselwirkung ihn braucht.</dd>
          <dt>R² für neue Würfe</dt><dd>Jeder Wurf wird aus allen anderen vorhergesagt. Ein hohes R² mit niedrigem Wert hier heißt: auswendig gelernt.</dd>
        </dl>
      </Part>
      <Part title="Was das Modell nicht erklärt">Die Punkte sollten ohne Muster um null liegen. Ein Trend heißt, dass sich unterwegs etwas geändert hat, etwa das Gummi.</Part>
    </>
  ),
  setting: (
    <>
      <Part title="Worum es geht">Ihr sucht eine Einstellung, mit der das Katapult im Mittel die Zielweite trifft.</Part>
      <Part title="Die Vorschläge">Die Tabelle nennt nur Werte, die es an eurem Katapult gibt. Oben steht, was das Ziel am besten trifft und nicht am Rand liegt.</Part>
      <Part title="Selbst wählen">Stellt alle Faktoren bis auf einen ein und lasst den letzten berechnen.</Part>
      <Part title="Nur im getesteten Bereich">Außerhalb habt ihr nichts gemessen. Dort kann das Modell falsch sein, ohne dass man es ihm ansieht.</Part>
    </>
  ),
  confirmation: (
    <>
      <Part title="Worum es geht">Stimmt das Modell? Das zeigen nur neue Würfe, die nicht in die Rechnung eingegangen sind.</Part>
      <Part title="Mit der festgelegten Einstellung">Werft genau so, wie ihr es festgelegt habt. Wer nachstellt, prüft nicht mehr die Prognose.</Part>
      <Part title="Worauf es beim Urteil ankommt">Vergleicht den Mittelwert eurer Würfe mit dem Bereich, den das Modell dafür erwartet. Nicht mit dem Ziel: Ein Modell kann stimmen, obwohl das Ziel verfehlt ist.</Part>
      <Part title="Wenn es nicht passt">Das ist ein Ergebnis, kein Scheitern. Fragt, was sich seit dem Versuch geändert hat: Gummi, Einstellung, Messung.</Part>
    </>
  ),
  control_chart: (
    <>
      <Part title="Worum es geht">Jeder Prozess schwankt. Die Regelkarte trennt die übliche Schwankung von besonderen Ereignissen.</Part>
      <Part title="Auffällig ist">
        <ul><li>ein Wurf außerhalb der Eingriffsgrenzen</li><li>ein ungewöhnlich großer Sprung zum Wurf davor</li><li>acht Würfe in Folge auf derselben Seite der Mitte</li></ul>
      </Part>
      <Part title="Häufiger Irrtum">Eingriffsgrenzen sind nicht die Toleranz. Sie kommen aus euren Würfen und sagen, was euer Katapult tut, nicht, was es soll.</Part>
      <Part title="Reihenfolge zählt">Die Karte stimmt nur, wenn die Werte in der Reihenfolge der Würfe eingetragen sind.</Part>
    </>
  ),
  capability: (
    <>
      <Part title="Worum es geht">Wie oft passt die Streuung in den Zielbereich, und liegt sie in der Mitte?</Part>
      <Part title="Formeln">
        <p className="formula">Cp = Breite des Zielbereichs ÷ 6 s</p>
        <p className="formula">Cpk = Abstand zur näheren Grenze ÷ 3 s</p>
      </Part>
      <Part title="Cpk lesen">
        <dl><dt>unter 0,67</dt><dd>nicht fähig</dd><dt>0,67 bis 1,0</dt><dd>nah dran</dd><dt>1,0 bis 1,33</dt><dd>gut für ein selbst gebautes Katapult</dd><dt>ab 1,33</dt><dd>fähig nach Industriemaßstab</dd></dl>
      </Part>
      <Part title="Cp viel größer als Cpk?">Dann ist die Streuung in Ordnung, aber die Lage nicht. Nachstellen hilft. Sind beide klein, hilft nur ein besseres Katapult.</Part>
    </>
  ),
  comparison: (
    <>
      <Part title="Worum es geht">Der Beleg für den Bericht: Was hat das Projekt gebracht?</Part>
      <Part title="Ehrlich vergleichen">Schaut getrennt auf Lage und Streuung. Die Einstellung verbessert meist die Lage; dass auch die Streuung kleiner wird, ist nicht selbstverständlich.</Part>
    </>
  ),
  reflection: <Part title="Worum es geht">Ein DMAIC-Projekt endet mit der Frage, was beim nächsten besser läuft. Eure Antworten sind eine gute Grundlage für den Bericht.</Part>,
};

export const explained = (step: string, template: Template) => (template === "full" ? FULL[step] : undefined) ?? SHORT[step] ?? null;

export const Lookup = ({ step, template }: { step: string; template: Template }) => <div className="lookup">{explained(step, template)}</div>;
