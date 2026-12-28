// Nachschlagen: Erklärungen stehen nur hier, nicht zwischen den Aufgaben. Gekürzt aus dem QM-Methodenhandbuch.

const Part = ({ title, children }: { title: string; children: React.ReactNode }) => <section><h3>{title}</h3>{children}</section>;

export const LOOKUP: Record<string, React.ReactNode> = {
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

export const Lookup = ({ step }: { step: string }) => <div className="lookup">{LOOKUP[step]}</div>;
