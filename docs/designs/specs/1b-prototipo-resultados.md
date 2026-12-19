# Entrega 1B — resultados do protótipo no GNOME Wayland

Ambiente: Ubuntu 26.04.1, GNOME Wayland, um monitor de 3440×1440 em escala 100%.
Comando: `lx-snippingtool --prototype-live`. Medições de 2026-12-19, um ciclo por variante.

| Variante | Transparência | Retirada | Resultado |
|---|---|---|---|
| Tela cheia | Não: o compositor pinta preto atrás da janela | Confirmada em 40 ms | Recorte 100% preto |
| Janela maximizada | Sim: 100% dos pontos internos inalterados, 0% enegrecidos | Confirmada em 30 ms; último quadro com o seletor aos 35 ms | Primeiro quadro limpo aos 71 ms |

## Conclusões

- O `softbuffer` do `tiny-skia` só cria buffers `Xrgb8888`; o seletor ao vivo exige superfície própria.
- No GNOME, usar janela maximizada. A posição dela não é informada pelo Wayland e é obtida
  localizando o marcador no próprio quadro.
- A barra superior e o dock ficam fora da janela (stream 3440×1440, janela 3440×1339 a partir de
  y=32) e não podem ser selecionados ao vivo.
- A retirada não pode ser dada como concluída só pela confirmação de apresentação: houve quadro
  com o seletor aos 35 ms, depois da confirmação aos 30 ms.

## Ainda não demonstrado

O aceite do plano pede 30 ciclos com cena animada e carga, além de outras escalas e de dois
monitores. A captura ao vivo continua fora do padrão.

## Integração ao app

`--mode rect --timing live` testado pelo usuário em 2026-12-19: o desktop continuou visível
durante a seleção, o editor abriu com o recorte e copiar e colar funcionou. Um ciclo.

`--timing live --quick` com a borda verde de 1 px testado pelo usuário em 2026-12-19: funcionou
(cópia sem abrir o editor). Um ciclo.

Dimensões durante a seleção: legíveis no monitor do usuário em 2026-12-19.

Notificação após `--quick` e "Edit" abrindo o editor a partir da memória: testados pelo usuário
em 2026-12-19, um ciclo. A notificação pelo portal não aparecia no GNOME (`InvalidApp`, app sem
`.desktop` instalado); o app passou a usar `org.freedesktop.Notifications`.

Atalho `Ctrl+Shift+S` com `--timing live --quick` testado pelo usuário em 2026-12-19: o GNOME
pediu o compartilhamento da tela na primeira vez e não repetiu na segunda.
