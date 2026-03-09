# Stockfish Classic - Specification technique de l'evaluation

Ce document constitue une specification complete et autosuffisante du systeme
d'evaluation. Il contient toutes les constantes, formules et algorithmes
necessaires pour reimplementer un moteur d'evaluation equivalent dans n'importe
quel langage.

Il s'agit d'une evaluation **classique** (pre-NNUE), entierement construite sur
des heuristiques manuelles.

---

## 1. Types fondamentaux

### 1.1 Le type Score (mg/eg en un seul entier)

Le score est un entier 32 bits encodant deux valeurs signees 16 bits :
- **Bits 0-15** : valeur milieu de partie (mg)
- **Bits 16-31** : valeur finale (eg)

Construction :

    make_score(mg, eg) = (eg_non_signe << 16) + mg

Extraction :

    mg_value(s) = (int16_t)(s & 0xFFFF)
    eg_value(s) = (int16_t)((s + 0x8000) >> 16)

Le decalage de `0x8000` a l'extraction corrige le "carry" qui se propage du
champ mg vers le champ eg lors des additions. Grace a cet encodage, les
operations `+` et `-` sur les Scores fonctionnent naturellement sur les deux
composantes simultanement.

### 1.2 Valeurs des pieces

| Piece   | mg   | eg   |
|---------|------|------|
| Pion    | 124  | 206  |
| Cavalier| 781  | 854  |
| Fou     | 825  | 915  |
| Tour    | 1276 | 1380 |
| Dame    | 2538 | 2682 |

### 1.3 Constantes globales

| Constante         | Valeur |
|-------------------|--------|
| Tempo             | 28     |
| PHASE_MIDGAME     | 128    |
| PHASE_ENDGAME     | 0      |
| MidgameLimit      | 15258  |
| EndgameLimit      | 3915   |
| SCALE_FACTOR_DRAW | 0      |
| SCALE_FACTOR_NORMAL | 64   |
| SCALE_FACTOR_MAX  | 128    |
| LazyThreshold1    | 1400   |
| LazyThreshold2    | 1300   |
| SpaceThreshold    | 12222  |

### 1.4 Bitmaps de reference

| Nom          | Definition                                  |
|--------------|---------------------------------------------|
| QueenSide    | Colonnes a, b, c, d                         |
| KingSide     | Colonnes e, f, g, h                         |
| CenterFiles  | Colonnes c, d, e, f                         |
| Center       | d4, d5, e4, e5                              |
| KingFlank[f] | Voir table ci-dessous                       |

Table KingFlank par colonne du roi :

    KingFlank[FILE_A] = QueenSide sans colonne d
    KingFlank[FILE_B] = QueenSide
    KingFlank[FILE_C] = QueenSide
    KingFlank[FILE_D] = CenterFiles
    KingFlank[FILE_E] = CenterFiles
    KingFlank[FILE_F] = KingSide
    KingFlank[FILE_G] = KingSide
    KingFlank[FILE_H] = KingSide sans colonne e

---

## 2. Tables piece-case (PSQT)

Chaque case stocke `valeur_piece + bonus_positionnel` sous forme (mg, eg).

Les tables sont symetriques par colonnes (seules les colonnes a-d sont definies,
sauf pour les pions). Pour les noirs, on retourne verticalement et on inverse
le signe.

### 2.1 Cavalier

Indexe par [rang][colonne a-d] :

    rang 1: (-175,-96) (-92,-65) (-74,-49) (-73,-21)
    rang 2: ( -77,-67) (-41,-54) (-27,-18) (-15,  8)
    rang 3: ( -61,-40) (-17,-27) (  6, -8) ( 12, 29)
    rang 4: ( -35,-35) (  8, -2) ( 40, 13) ( 49, 28)
    rang 5: ( -34,-45) ( 13,-16) ( 44,  9) ( 51, 39)
    rang 6: (  -9,-51) ( 22,-44) ( 58,-16) ( 53, 17)
    rang 7: ( -67,-69) (-27,-50) (  4,-51) ( 37, 12)
    rang 8: (-201,-100)(-83,-88) (-56,-56) (-26,-17)

### 2.2 Fou

    rang 1: (-53,-57) ( -5,-30) ( -8,-37) (-23,-12)
    rang 2: (-15,-37) (  8,-13) ( 19,-17) (  4,  1)
    rang 3: ( -7,-16) ( 21, -1) ( -5, -2) ( 17, 10)
    rang 4: ( -5,-20) ( 11, -6) ( 25,  0) ( 39, 17)
    rang 5: (-12,-17) ( 29, -1) ( 22,-14) ( 31, 15)
    rang 6: (-16,-30) (  6,  6) (  1,  4) ( 11,  6)
    rang 7: (-17,-31) (-14,-20) (  5, -1) (  0,  1)
    rang 8: (-48,-46) (  1,-42) (-14,-37) (-23,-24)

### 2.3 Tour

    rang 1: (-31, -9) (-20,-13) (-14,-10) ( -5, -9)
    rang 2: (-21,-12) (-13, -9) ( -8, -1) (  6, -2)
    rang 3: (-25,  6) (-11, -8) ( -1, -2) (  3, -6)
    rang 4: (-13, -6) ( -5,  1) ( -4, -9) ( -6,  7)
    rang 5: (-27, -5) (-15,  8) ( -4,  7) (  3, -6)
    rang 6: (-22,  6) ( -2,  1) (  6, -7) ( 12, 10)
    rang 7: ( -2,  4) ( 12,  5) ( 16, 20) ( 18, -5)
    rang 8: (-17, 18) (-19,  0) ( -1, 19) (  9, 13)

### 2.4 Dame

    rang 1: (  3,-69) ( -5,-57) ( -5,-47) (  4,-26)
    rang 2: ( -3,-55) (  5,-31) (  8,-22) ( 12, -4)
    rang 3: ( -3,-39) (  6,-18) ( 13, -9) (  7,  3)
    rang 4: (  4,-23) (  5, -3) (  9, 13) (  8, 24)
    rang 5: (  0,-29) ( 14, -6) ( 12,  9) (  5, 21)
    rang 6: ( -4,-38) ( 10,-18) (  6,-12) (  8,  1)
    rang 7: ( -5,-50) (  6,-27) ( 10,-24) (  8, -8)
    rang 8: ( -2,-75) ( -2,-52) (  1,-43) ( -2,-36)

### 2.5 Roi

    rang 1: (271,  1) (327, 45) (271, 85) (198, 76)
    rang 2: (278, 53) (303,100) (234,133) (179,135)
    rang 3: (195, 88) (258,130) (169,169) (120,175)
    rang 4: (164,103) (190,156) (138,172) ( 98,172)
    rang 5: (154, 96) (179,166) (105,199) ( 70,199)
    rang 6: (123, 92) (145,172) ( 81,184) ( 31,191)
    rang 7: ( 88, 47) (120,121) ( 65,116) ( 33,131)
    rang 8: ( 59, 11) ( 89, 59) ( 45, 73) ( -1, 78)

### 2.6 Pion (table complete, 8 colonnes)

Indexe par [rang][colonne a-h] (rang 1 = vide, rang 8 = promotion, pas de bonus):

    rang 2: (  3,-10) (  3, -6) ( 10, 10) ( 19,  0) ( 16, 14) ( 19,  7) (  7, -5) ( -5,-19)
    rang 3: ( -9,-10) (-15,-10) ( 11,-10) ( 15,  4) ( 32,  4) ( 22,  3) (  5, -6) (-22, -4)
    rang 4: ( -4,  6) (-23, -2) (  6, -8) ( 20, -4) ( 40,-13) ( 17,-12) (  4,-10) ( -8, -9)
    rang 5: ( 13, 10) (  0,  5) (-13,  4) (  1, -5) ( 11, -5) ( -2, -5) (-13, 14) (  5,  9)
    rang 6: (  5, 28) (-12, 20) ( -7, 21) ( 22, 28) ( -8, 30) ( -5,  7) (-15,  6) ( -8, 13)
    rang 7: ( -7,  0) (  7,-11) ( -3, 12) (-13, 21) (  5, 25) (-16, 19) ( 10,  4) ( -8,  7)

### 2.7 Initialisation

Pour chaque piece `pc` et chaque case `s` :

    psq[pc][s] = PieceValue[pc] + Bonus[type(pc)][rang(s)][edge_distance(colonne(s))]
    // sauf pion : psq[PAWN][s] = PawnValue + PBonus[rang(s)][colonne(s)]

Pour les noirs : `psq[noir_pc][flip_rang(s)] = -psq[blanc_pc][s]`

La fonction `edge_distance(f)` retourne : min(f, 7-f), soit 0 pour a/h, 1 pour
b/g, 2 pour c/f, 3 pour d/e.

---

## 3. Materiel et desequilibre

### 3.1 Table de hachage materiel

- 8192 entrees, indexees par cle materielle (hash de la composition de pieces)
- Stocke : phase de jeu, desequilibre, facteurs d'echelle, pointeurs vers
  fonctions specialisees

### 3.2 Phase de jeu

    npm = clamp(npm_blanc + npm_noir, EndgameLimit, MidgameLimit)
    phase = (npm - EndgameLimit) * 128 / (MidgameLimit - EndgameLimit)

Ou `npm` = materiel non-pion total. Resultat : 0 (finale pure) a 128 (milieu
de partie pur).

### 3.3 Desequilibre polynomial

Formule du second degre par Tord Romstad. Les types de pieces sont numerotes :

    0 = paire_de_fous (booleen: nombre_de_fous > 1)
    1 = pion
    2 = cavalier
    3 = fou
    4 = tour
    5 = dame

**Matrice QuadraticOurs** (interaction entre nos propres pieces) :

    [paire_fous] : 1438
    [pion]       : 40,  38
    [cavalier]   : 32, 255,  -62
    [fou]        :  0, 104,    4,    0
    [tour]       :-26,  -2,   47,  105, -208
    [dame]       :-189, 24,  117,  133, -134,  -6

**Matrice QuadraticTheirs** (interaction avec les pieces adverses) :

    [paire_fous] : (vide)
    [pion]       : 36
    [cavalier]   :  9,  63
    [fou]        : 59,  65,  42
    [tour]       : 46,  39,  24,  -24
    [dame]       : 97, 100, -42,  137, 268

**Algorithme** (pour un camp `Us`) :

    bonus = 0
    pour chaque type pt1 de 0 a 5 :
        si count[Us][pt1] == 0 : continuer
        v = QuadraticOurs[pt1][pt1] * count[Us][pt1]
        pour chaque type pt2 de 0 a pt1-1 :
            v += QuadraticOurs[pt1][pt2] * count[Us][pt2]
               + QuadraticTheirs[pt1][pt2] * count[Them][pt2]
        bonus += count[Us][pt1] * v

    desequilibre_total = (imbalance(WHITE) - imbalance(BLACK)) / 16

Le resultat est stocke comme Score(v, v) -- identique en mg et eg.

### 3.4 Facteurs d'echelle generiques

Quand un camp n'a pas de pions et un leger avantage materiel :

    si npm_avantage < RookValueMg (1276) :
        facteur = SCALE_FACTOR_DRAW (0)    // ex: KNK, KBK
    sinon si npm_adversaire <= BishopValueMg (825) :
        facteur = 4                         // ex: KRKB
    sinon :
        facteur = 14                        // ex: KRKBN

---

## 4. Structure de pions

### 4.1 Table de hachage

131072 entrees. Cle = hash des seuls pions. Stocke : score de pions,
bitmaps des pions passes, attaques de pions, span d'attaques, securite du roi.

### 4.2 Pions connectes

Table de bonus par rang relatif :

    Connected[1] = 0
    Connected[2] = 7
    Connected[3] = 8
    Connected[4] = 12
    Connected[5] = 29
    Connected[6] = 48
    Connected[7] = 86

Formule pour un pion connecte (avec support ou phalanx) :

    v = Connected[rang] * (2 + est_phalanx - est_oppose) + 21 * popcount(support)
    score += (v, v * (rang - 2) / 4)

Ou :
- `phalanx` = pion ami sur la meme rangee et colonne adjacente
- `support` = pion ami une rangee derriere sur colonne adjacente
- `oppose` = pion adverse devant sur la meme colonne

### 4.3 Penalites structurelles

| Defaut          | mg  | eg  | Condition                                                |
|-----------------|-----|-----|----------------------------------------------------------|
| Isolated        |   5 |  15 | Aucun pion ami sur colonnes adjacentes, pas connecte     |
| Backward        |   9 |  24 | Derriere tous voisins, case d'avancement attaquee/bloquee|
| Doubled         |  11 |  56 | Pion ami derriere sur meme colonne (si pas de support)   |
| WeakLever       |   0 |  56 | 2+ leviers adverses possibles (si pas de support)        |
| WeakUnopposed   |  13 |  27 | Ajoute a Isolated ou Backward si pas de vis-a-vis        |
| BlockedPawn[0]  | -11 |  -4 | Bonus pour pion bloque au rang 5                         |
| BlockedPawn[1]  |  -3 |   4 | Bonus pour pion bloque au rang 6                         |

**Definition precise d'un pion arriere** :

    backward = (aucun voisin sur rangees devant la case d'avancement)
               ET (case d'avancement bloquee OU levier_push possible)

**Pions doubles** : un pion est double si un autre pion ami est present
directement derriere lui sur la meme colonne. Penalite appliquee uniquement
si le pion n'a pas de support.

### 4.4 Identification des pions passes

Un pion est passe si aucun pion adverse ne peut le bloquer ou le capturer en
avancant. Trois conditions alternatives :

    (a) stoppers == lever   (pas d'obstacle sauf ceux qu'on peut capturer)
    (b) stoppers == leverPush ET popcount(phalanx) >= popcount(leverPush)
    (c) stoppers == blocked ET rang >= 5 ET support peut pousser en securite

ET aucun pion ami devant sur la meme colonne.

Ou :
- `stoppers` = pions adverses dans le span du pion passe (devant, colonnes -1/0/+1)
- `lever` = pions adverses attaques par ce pion maintenant
- `leverPush` = pions adverses qui seraient attaques apres avancement
- `blocked` = pion adverse directement devant

### 4.5 Comptage de pions bloques

    blockedCount += popcount(pions_pousses_d_une_case & (pions_adverses | double_attaques_adverses))

Utilise plus tard dans le calcul d'espace.

### 4.6 Abri du roi (shelter)

Table ShelterStrength par [distance_au_bord][rang_du_pion_ami] :

    d=0: ( -6, 81, 93, 58, 39, 18,  25)
    d=1: (-43, 61, 35,-49,-29,-11, -63)
    d=2: (-10, 75, 23, -2, 32,  3, -45)
    d=3: (-39,-13,-29,-52,-48,-67,-166)

Ou `d = edge_distance(colonne)` et rang 0 = pas de pion ou pion derriere le roi.

### 4.7 Tempete de pions (storm)

Table UnblockedStorm par [distance_au_bord][rang_du_pion_adverse] :

    d=0: ( 85,-289,-166, 97, 50, 45, 50)
    d=1: ( 46, -25, 122, 45, 37,-10, 20)
    d=2: ( -6,  51, 168, 34, -2,-22,-14)
    d=3: (-15, -11, 101,  4, 11,-15,-29)

Table BlockedStorm (quand nos pions sont directement devant les leurs) :

    rang:  0     1     2        3       4       5      6
          (0,0) (0,0) (76,78) (-10,15) (-7,10) (-4,6) (-1,2)

### 4.8 Algorithme d'evaluation shelter/storm

    bonus = (5, 5)   // base
    centre = clamp(colonne_roi, FILE_B, FILE_G)

    pour chaque colonne f de (centre-1) a (centre+1) :
        ourRank = rang relatif du pion ami le plus avance sur f (0 si absent)
        theirRank = rang relatif du pion adverse le plus avance sur f (0 si absent)
        d = edge_distance(f)

        bonus += (ShelterStrength[d][ourRank], 0)

        si ourRank > 0 ET ourRank == theirRank - 1 :    // pions opposes
            bonus -= BlockedStorm[theirRank]
        sinon :
            bonus -= (UnblockedStorm[d][theirRank], 0)

Le meilleur abri est choisi parmi : position actuelle, apres petit roque (G1/G8),
apres grand roque (C1/C8) - compare par composante mg uniquement.

### 4.9 Roi en finale

    minPawnDist = distance minimale entre le roi et ses pions (max 6)
    bonus -= (0, 16 * minPawnDist)

---

## 5. Pipeline principal de l'evaluation

### 5.1 Ordre d'execution

    1. Sonder la table materielle
       -> si finale specialisee : retourner evaluation exacte
    2. score = psq_score_incremental + desequilibre + contempt
    3. score += pawn_score(WHITE) - pawn_score(BLACK)
    4. TEST LAZY 1 : si |avg(mg,eg)| > 1400 + npm/64 -> sauter a etape 10
    5. Initialiser bitmaps d'attaques (roi, pions, mobilityArea, kingRing)
    6. Evaluer pieces : cavaliers, fous, tours, dames (accumule mobilite)
    7. score += mobilite(WHITE) - mobilite(BLACK)
    8. score += roi(WHITE) - roi(BLACK) + passes(WHITE) - passes(BLACK)
    9. TEST LAZY 2 : si |avg(mg,eg)| > 1300 + npm/64 -> sauter a etape 10
       sinon : score += menaces(WHITE) - menaces(BLACK) + espace(WHITE) - espace(BLACK)
    10. v = winnable(score)   // interpolation + ajustements
    11. v = (v / 16) * 16    // granularite
    12. v = (camp_au_trait == WHITE ? v : -v) + 28    // tempo
    13. v = v * (100 - compteur_50_coups) / 100       // amortissement

### 5.2 Initialisation des bitmaps

**Zone de mobilite** (cases ou la mobilite est comptee) :

    mobilityArea[Us] = ~( pions_bloques_ou_rangs_1_2[Us]
                        | pieces(Us, ROI, DAME)
                        | blockers_pour_roi(Us)
                        | attaques_pion(adversaire) )

**Anneau royal** :

    s = (clamp(colonne_roi, B, G), clamp(rang_roi, 2, 7))
    kingRing[Us] = attaques_roi(s) | s
    kingRing[Us] &= ~doubles_attaques_pions[Us]   // retirer cases doublement protegees par pions

**Compteurs d'attaque initialises** :

    kingAttackersCount[Them] = popcount(kingRing[Us] & attaques_pion(Them))
    kingAttackersWeight[Them] = 0
    kingAttacksCount[Them] = 0

---

## 6. Evaluation des pieces

### 6.1 Attaques aux rayons X

- **Fou** : genere ses attaques en ignorant les dames (voit a travers)
- **Tour** : genere ses attaques en ignorant les dames ET les autres tours amies
- **Cavalier/Dame** : attaques normales

Si la piece est clouee (bloqueur pour notre roi), ses attaques sont restreintes
a la ligne entre le roi et le cloueur.

### 6.2 Contribution a la securite du roi

Pour chaque piece qui attaque le kingRing adverse :

    kingAttackersCount[Us]++
    kingAttackersWeight[Us] += KingAttackWeights[type_piece]
    kingAttacksCount[Us] += popcount(attaques & attaques_roi_adverse)

Poids d'attaque par type :

    KingAttackWeights = { 0, 0, 81, 52, 44, 10 }
                          -  P   N   B   R   Q

### 6.3 Tables de mobilite completes

**Cavalier** (0-8 cases) :

    (-62,-81) (-53,-56) (-12,-31) ( -4,-16) (  3,  5)
    ( 13, 11) ( 22, 17) ( 28, 20) ( 33, 25)

**Fou** (0-13 cases) :

    (-48,-59) (-20,-23) ( 16, -3) ( 26, 13) ( 38, 24)
    ( 51, 42) ( 55, 54) ( 63, 57) ( 63, 65) ( 68, 73)
    ( 81, 78) ( 81, 86) ( 91, 88) ( 98, 97)

**Tour** (0-14 cases) :

    (-60,-78) (-20,-17) (  2, 23) (  3, 39) (  3, 70)
    ( 11, 99) ( 22,103) ( 31,121) ( 40,134) ( 40,139)
    ( 41,158) ( 48,164) ( 57,168) ( 57,169) ( 62,172)

**Dame** (0-27 cases) :

    (-30,-48) (-12,-30) ( -8, -7) ( -9, 19) ( 20, 40)
    ( 23, 55) ( 23, 59) ( 35, 75) ( 38, 78) ( 53, 96)
    ( 64, 96) ( 65,100) ( 65,121) ( 66,127) ( 67,131)
    ( 67,133) ( 72,136) ( 72,141) ( 77,147) ( 79,150)
    ( 93,151) (108,168) (108,168) (108,171) (110,182)
    (114,182) (114,192) (116,219)

### 6.4 Avant-postes (outposts)

Cases d'avant-poste = rangs 4-6, protegees par un pion ami, hors du span
d'attaque des pions adverses.

    Outpost[CAVALIER] = (56, 36)
    Outpost[FOU]      = (30, 23)
    ReachableOutpost  = (31, 22)    // cavalier peut atteindre un avant-poste
    BadOutpost        = (-7, 36)    // cavalier sur avant-poste lateral sans cibles

**Condition BadOutpost** (cavalier uniquement) :
- Sur un avant-poste hors des colonnes centrales (c-f)
- N'attaque aucune piece non-pion adverse
- Maximum 1 piece non-pion adverse sur le meme flanc

### 6.5 Constantes par piece

| Constante            | mg  | eg  | Description                                      |
|----------------------|-----|-----|--------------------------------------------------|
| KingProtector[N]     |   8 |   9 | Malus par unite de distance cavalier-roi ami      |
| KingProtector[B]     |   6 |   9 | Malus par unite de distance fou-roi ami           |
| MinorBehindPawn      |  18 |   3 | Bonus piece mineure derriere un pion              |
| BishopPawns          |   3 |   7 | Malus par pion ami de meme couleur de case        |
| BishopXRayPawns      |   4 |   5 | Malus par pion adverse sur diagonale du fou       |
| LongDiagonalBishop   |  45 |   0 | Bonus si le fou voit les 2 cases centrales        |
| BishopOnKingRing     |  24 |   0 | Bonus si le fou tire sur le kingRing adverse      |
| CorneredBishop       |  50 |  50 | Penalite de base pour fou coince (Chess960)       |
| RookOnFile[semi]     |  19 |   7 | Bonus colonne semi-ouverte                        |
| RookOnFile[open]     |  48 |  29 | Bonus colonne ouverte                             |
| RookOnQueenFile      |   6 |  11 | Bonus colonne contenant une dame                  |
| RookOnKingRing       |  16 |   0 | Bonus tour sur colonne du kingRing adverse        |
| TrappedRook          |  55 |  13 | Penalite tour piegee (mob <= 3)                   |
| WeakQueen            |  56 |  15 | Penalite dame exposee a clouage/decouverte        |
| QueenInfiltration    |  -2 |  14 | Bonus dame sur case faible en territoire ennemi   |

### 6.6 Formules detaillees par piece

**Fou - penalite mauvais fou** :

    multiplicateur = (1 - bool(attaques_pion_ami & case_fou))
                   + popcount(pions_bloques_amis & CenterFiles)
    score -= BishopPawns * nb_pions_meme_couleur * multiplicateur

**Fou - grande diagonale** :

    si le fou voit plus d'une case du Centre (d4,d5,e4,e5) en traversant seulement
    les pions : score += LongDiagonalBishop

**Fou coince (Chess960)** :

    si le fou est en a1/h1 (relatif) et un pion ami bloque sa diagonale :
        si la case 2 rangs devant est aussi bloquee : penalite = 4 * CorneredBishop
        sinon si un 2e pion ami bloque : penalite = 2 * CorneredBishop
        sinon : penalite = CorneredBishop

**Tour piegee** :

    si mobilite <= 3 ET roi et tour du meme cote :
        score -= TrappedRook * (1 + perte_droit_de_roque)
    Ou perte_droit_de_roque = !pos.castling_rights(Us)

**Dame - decouverte/clouage** :

    si slider_blockers(pieces_adverses(TOUR,FOU), case_dame, pinners) :
        score -= WeakQueen

**Dame - infiltration** :

    si rang_relatif > 4 ET case hors du span d'attaque des pions adverses :
        score += QueenInfiltration

---

## 7. Securite du roi

### 7.1 Echecs en securite

Valeurs de bonus pour echec en securite par [type][simple/multiple] :

    SafeCheck[CAVALIER]  = {  792, 1283 }
    SafeCheck[FOU]       = {  645,  967 }
    SafeCheck[TOUR]      = { 1084, 1897 }
    SafeCheck[DAME]      = {  772, 1119 }

Definitions :
- **Case sure pour echec** : non occupee par piece amie adverse, et soit non
  attaquee par nous, soit (faible ET doublement attaquee par adversaire)
- **Faible** : attaquee par adversaire ET defendue au plus par roi ou dame
- `more_than_one(checks)` determine si simple ou multiple

Hierarchie : les echecs de tour priment sur ceux de dame (on ne compte un echec
de dame que depuis une case qui ne permet pas un echec de tour). Les echecs de
fou ne sont comptes que depuis des cases qui ne permettent pas un echec de dame.

Les echecs non surs sont comptes separement (`unsafeChecks`).

### 7.2 Attaques sur le flanc royal

    b1 = attaques_adverses(ALL) & KingFlank[colonne_roi] & Camp
    b2 = b1 & double_attaques_adverses
    b3 = attaques_amies(ALL) & KingFlank[colonne_roi] & Camp

    kingFlankAttack  = popcount(b1) + popcount(b2)
    kingFlankDefense = popcount(b3)

Ou `Camp` = les 5 rangees de notre cote (excluant les 3 rangees du fond adverse).

### 7.3 Formule complete du danger royal

    kingDanger =
          kingAttackersCount * kingAttackersWeight
        + 185 * popcount(kingRing & weak)
        + 148 * popcount(unsafeChecks)
        +  98 * popcount(blockers_pour_roi)
        +  69 * kingAttacksCount
        +   3 * kingFlankAttack * kingFlankAttack / 8
        +  mg_value(mobilite_adverse - mobilite_amie)
        - 873 * (adversaire_n_a_pas_de_dame)
        - 100 * bool(attaques_cavalier_ami & attaques_roi_ami)
        -   6 * mg_value(score_shelter) / 8
        -   4 * kingFlankDefense
        +  37

### 7.4 Transformation en score

    si kingDanger > 100 :
        score -= (kingDanger^2 / 4096, kingDanger / 16)

### 7.5 Penalites supplementaires

    si aucun pion sur KingFlank[colonne_roi] :
        score -= PawnlessFlank = (17, 95)

    score -= FlankAttacks * kingFlankAttack
    // FlankAttacks = (8, 0)

---

## 8. Menaces

### 8.1 Definitions

    stronglyProtected = attaques_pion_adverses
                      | (double_attaques_adverses & ~double_attaques_amies)

    defended = pieces_non_pion_adverses & stronglyProtected

    weak = pieces_adverses & ~stronglyProtected & attaquees_par_nous

### 8.2 Tables de menaces

**ThreatByMinor** (piece mineure attaquant une piece defended|weak) :

    [PION]     = (  5, 32)
    [CAVALIER] = ( 57, 41)
    [FOU]      = ( 77, 56)
    [TOUR]     = ( 88,119)
    [DAME]     = ( 79,161)

**ThreatByRook** (tour attaquant une piece weak) :

    [PION]     = (  3, 46)
    [CAVALIER] = ( 37, 68)
    [FOU]      = ( 42, 60)
    [TOUR]     = (  0, 38)
    [DAME]     = ( 58, 41)

### 8.3 Autres menaces

| Terme                | mg  | eg  | Condition                                         |
|----------------------|-----|-----|---------------------------------------------------|
| ThreatByKing         |  24 |  89 | Roi attaque une piece faible                      |
| Hanging              |  69 |  36 | Piece faible ET non defendue du tout              |
| WeakQueenProtection  |  14 |   0 | Piece faible defendue uniquement par la dame       |
| RestrictedPiece      |   7 |   7 | Par piece adverse attaquee ET non solidement protegee |
| ThreatBySafePawn     | 173 |  94 | Par piece non-pion attaquee par pion en securite   |
| ThreatByPawnPush     |  48 |  39 | Par piece non-pion menacee par poussee de pion     |
| KnightOnQueen        |  16 |  11 | Cavalier visant la dame depuis case sure           |
| SliderOnQueen        |  60 |  18 | Piece longue portee visant la dame avec double attaque |

**Formule pour les menaces sur la dame** (seulement si l'adversaire a exactement 1 dame) :

    queenImbalance = (nombre_total_dames == 1)

    score += KnightOnQueen * popcount(cases_cavalier_visant_dame & safe) * (1 + queenImbalance)
    score += SliderOnQueen * popcount(cases_slider_visant_dame & safe & double_attaques) * (1 + queenImbalance)

### 8.4 Poussees de pion menacantes

    poussees = shift_avant(pions_amis) & ~pieces_occupees
    poussees |= shift_avant(poussees & rang_3) & ~pieces_occupees   // double poussee
    poussees &= ~attaques_pion_adverses & cases_sures

    score += ThreatByPawnPush * popcount(attaques_pion(poussees) & pieces_non_pion_adverses)

---

## 9. Pions passes (evaluation detaillee)

### 9.1 Filtrage des passes bloques

Avant d'evaluer, les pions passes bloques par un pion adverse directement devant
sont retires SAUF si un pion ami peut aider :

    helpers = pions_amis_pousses_d_une_case & ~pieces_adverses
            & (~double_attaques_adverses | attaques_amies)
    passes_bloques_sans_aide sont retires

### 9.2 Bonus de base par rang

    PassedRank[1] = (  0,   0)
    PassedRank[2] = ( 10,  28)
    PassedRank[3] = ( 17,  33)
    PassedRank[4] = ( 15,  41)
    PassedRank[5] = ( 62,  72)
    PassedRank[6] = (168, 177)
    PassedRank[7] = (276, 260)

Reduction par distance au centre :

    PassedFile = (11, 8)
    bonus -= PassedFile * edge_distance(colonne)

### 9.3 Proximite des rois (rang > 3 seulement)

    w = 5 * rang_relatif - 13
    blockSq = case juste devant le pion

    king_proximity(couleur, case) = min(distance(roi[couleur], case), 5)

    bonus_eg += ( king_proximity(adversaire, blockSq) * 19 / 4
                - king_proximity(ami, blockSq) * 2 ) * w

    si rang != 7 (pas sur avant-derniere rangee) :
        bonus_eg -= king_proximity(ami, blockSq + avance) * w

### 9.4 Securite du chemin de promotion (rang > 3, case devant vide)

    squaresToQueen = cases_devant_sur_meme_colonne
    unsafeSquares = span_du_pion_passe (colonne -1/0/+1 devant)

    si aucune piece adverse derriere sur la colonne (tour/dame en defense) :
        unsafeSquares &= attaques_adverses(ALL)

    k = 35 si !unsafeSquares                        // chemin totalement libre
      = 20 si !(unsafeSquares & squaresToQueen)      // chemin libre, flancs attaques
      =  9 si !(unsafeSquares & blockSq)             // case de blocage sure
      =  0 sinon

    si piece amie derriere sur colonne OU blockSq attaquee par nous :
        k += 5

    bonus += (k * w, k * w)

---

## 10. Espace

Seulement evalue si `npm_total >= SpaceThreshold (12222)`.

### 10.1 Masque spatial

    SpaceMask[WHITE] = CenterFiles & (Rang2 | Rang3 | Rang4)
    SpaceMask[BLACK] = CenterFiles & (Rang7 | Rang6 | Rang5)

### 10.2 Algorithme

    safe = SpaceMask & ~pions_amis & ~attaques_pion_adverses

    behind = pions_amis
    behind |= shift_arriere(behind)          // 1 rang derriere
    behind |= shift_arriere_2x(behind)       // 2-3 rangs derriere

    bonus = popcount(safe) + popcount(behind & safe & ~attaques_adverses(ALL))

    weight = nombre_pieces(Us) - 3 + min(blocked_count, 9)

    score += (bonus * weight * weight / 16, 0)    // composante mg uniquement

---

## 11. Gagnabilite et interpolation finale (winnable)

### 11.1 Outflanking et indicateurs

    outflanking = distance_colonnes(roi_blanc, roi_noir)
                - distance_rangees(roi_blanc, roi_noir)

    pawnsOnBothFlanks = pions_sur_QueenSide ET pions_sur_KingSide

    almostUnwinnable = outflanking < 0 ET !pawnsOnBothFlanks

    infiltration = rang_roi_blanc > RANG_4 OU rang_roi_noir < RANG_5

### 11.2 Complexite

    complexity =   9 * nombre_pions_passes
                + 12 * nombre_pions_total
                +  9 * outflanking
                + 21 * pawnsOnBothFlanks
                + 24 * infiltration
                + 51 * (aucun_materiel_non_pion)
                - 43 * almostUnwinnable
                - 110

### 11.3 Ajustement d'initiative

    sign_mg = (mg > 0) - (mg < 0)     // -1, 0, ou +1
    sign_eg = (eg > 0) - (eg < 0)

    u = sign_mg * clamp(complexity + 50, -|mg|, 0)
    v = sign_eg * max(complexity, -|eg|)

    mg += u
    eg += v

L'initiative ne peut pas inverser le signe de mg. Pour eg, elle peut tirer vers
zero mais pas inverser.

### 11.4 Facteur d'echelle dans winnable

Determine le camp fort (celui avec eg > 0), puis interroge la table materielle
pour un facteur d'echelle specifique.

Si le facteur est NORMAL (64), des heuristiques generiques s'appliquent :

**Fous de couleurs opposees** :
- Si npm de chaque camp == BishopValueMg (fous seuls) :
  `sf = 18 + 4 * nombre_pions_passes_camp_fort`
- Sinon : `sf = 22 + 3 * nombre_pieces_camp_fort`

**Tours seules de chaque cote** (npm == RookValueMg chacun) :
- Difference de pions <= 1, pions du camp fort sur un seul flanc,
  roi adverse pres de ses pions : `sf = 36`

**Une seule dame au total** :
- `sf = 37 + 3 * (pieces_mineures_du_camp_sans_dame)`

**Defaut** :
- `sf = min(64, 36 + 7 * pions_camp_fort)`

### 11.5 Interpolation graduee (tapered eval)

    v = mg * phase + eg * (128 - phase) * sf / 64
    v /= 128

Ou `phase` est la phase de jeu (0-128) et `sf` le facteur d'echelle.

---

## 12. Ajustements finaux

### 12.1 Granularite

    v = (v / 16) * 16

Arrondi vers zero au multiple de 16. Elimine le bruit des petites differences.

### 12.2 Tempo

    v = (camp_au_trait == WHITE ? v : -v) + 28

Le camp au trait recoit toujours un bonus de 28 centipions (environ 0.14 pion en
unites eg, ou 0.23 en unites mg).

### 12.3 Amortissement 50 coups

    v = v * (100 - compteur_50_coups) / 100

Le score s'attenue lineairement a mesure que la regle des 50 coups approche.
A 50 coups reversibles : score divise par 2. A 100 coups : score = 0.

---

## 13. Bitmaps d'attaques

### 13.1 Structures

| Bitmap                         | Description                                        |
|--------------------------------|----------------------------------------------------|
| attackedBy[couleur][type]      | Cases attaquees par ce type de piece                |
| attackedBy[couleur][ALL_PIECES]| Union de toutes les attaques d'une couleur          |
| attackedBy2[couleur]           | Cases attaquees par 2+ pieces de meme couleur       |
| kingRing[couleur]              | Zone royale etendue (roi + cases adjacentes)        |
| mobilityArea[couleur]          | Cases valides pour le calcul de mobilite            |

### 13.2 Construction de attackedBy2

    attackedBy2 = double_attaques_pions | (attaques_roi & attaques_pions)

Pendant l'evaluation des pieces, pour chaque piece :

    attackedBy2 |= attackedBy[ALL_PIECES] & attaques_de_cette_piece

### 13.3 Definition de kingRing

Le kingRing est construit autour d'une version "clampee" de la position du roi :

    s = (clamp(col_roi, B, G), clamp(rang_roi, 2, 7))
    kingRing = attaques_roi(s) | s

Puis on retire les cases doublement protegees par les pions :

    kingRing &= ~double_attaques_pions

---

## 14. Finales specialisees

### 14.1 Fonctions d'evaluation exacte

| Code  | Configuration     | Description                                |
|-------|-------------------|--------------------------------------------|
| KXK   | K+materiel vs K   | Mat generique contre roi seul              |
| KBNK  | KBN vs K          | Mat du fou et cavalier                     |
| KNNK  | KNN vs K          | Deux cavaliers vs roi (nulle technique)    |
| KNNKP | KNN vs KP         | Deux cavaliers vs roi et pion              |
| KPK   | KP vs K           | Pion et roi vs roi (utilise bitbase)       |
| KRKP  | KR vs KP          | Tour vs pion                               |
| KRKB  | KR vs KB          | Tour vs fou                                |
| KRKN  | KR vs KN          | Tour vs cavalier                           |
| KQKP  | KQ vs KP          | Dame vs pion                               |
| KQKR  | KQ vs KR          | Dame vs tour                               |

### 14.2 Fonctions d'echelle (ScaleFactor)

| Code    | Configuration      | Description                               |
|---------|--------------------|-------------------------------------------|
| KBPsK   | KB+pions vs K      | Fou + pions vs roi seul                   |
| KQKRPs  | KQ vs KR+pions     | Dame vs tour et pions                     |
| KRPKR   | KRP vs KR          | Tour et pion vs tour                      |
| KRPKB   | KRP vs KB          | Tour et pion vs fou                       |
| KRPPKRP | KRPP vs KRP        | 2 tours+pions                             |
| KPsK    | K+pions vs K       | Pions vs roi seul                         |
| KBPKB   | KBP vs KB          | Fou et pion vs fou                        |
| KBPPKB  | KBPP vs KB         | Fou et 2 pions vs fou                     |
| KBPKN   | KBP vs KN          | Fou et pion vs cavalier                   |
| KPKP    | KP vs KP           | Pion vs pion                              |

### 14.3 Detection automatique

La detection se fait dans `Material::probe()` par correspondance de cle
materielle (hash) puis par regles generiques :

    1. Chercher une fonction d'evaluation exacte par cle dans la map
    2. Tester si c'est une position KXK (un camp a seulement le roi,
       l'autre a au moins une tour de materiel)
    3. Chercher une fonction d'echelle par cle dans la map
    4. Tester les configurations generiques (KBPsK, KQKRPs, KPsK, KPKP)
    5. Appliquer les facteurs d'echelle generiques (section 3.4)

---

## 15. Systeme de Contempt

Le contempt est un Score (mg, eg) ajoute au score initial :

    score = psq_score + desequilibre + contempt

Il est stocke dans `thread->contempt` et configure dynamiquement par la
recherche. Un contempt positif encourage a eviter les nulles (le moteur
surestime sa position). Un contempt negatif encourage les nulles.

Le contempt est remis a zero lors du trace d'evaluation.

---

## Annexe A : Glossaire des fonctions bitmap requises

| Fonction                     | Description                                           |
|------------------------------|-------------------------------------------------------|
| popcount(bb)                 | Nombre de bits a 1                                    |
| attacks_bb<TYPE>(sq, occ)    | Cases attaquees par TYPE depuis sq avec occupation occ |
| pawn_attacks_bb<C>(bb)       | Attaques de tous les pions du bitmap                  |
| pawn_double_attacks_bb<C>(bb)| Cases attaquees par 2+ pions                          |
| forward_file_bb(C, sq)       | Cases devant sur meme colonne                         |
| forward_ranks_bb(C, sq)      | Toutes les cases devant (rangees)                     |
| passed_pawn_span(C, sq)      | Colonnes -1/0/+1 devant (zone de passage)             |
| pawn_attack_span(C, sq)      | Colonnes -1/+1 devant (zone d'attaque)                |
| adjacent_files_bb(sq)        | Colonnes adjacentes a la colonne de sq                |
| line_bb(sq1, sq2)            | Ligne passant par sq1 et sq2                          |
| file_bb(sq)                  | Toute la colonne de sq                                |
| rank_bb(sq)                  | Toute la rangee de sq                                 |
| shift<Dir>(bb)               | Decaler le bitmap d'une direction                     |
| edge_distance(f)             | min(f, 7-f)                                           |
| distance(sq1, sq2)           | max(|col1-col2|, |rang1-rang2|) (Chebyshev)           |
| distance<File>(sq1, sq2)     | |col1 - col2|                                         |
| distance<Rank>(sq1, sq2)     | |rang1 - rang2|                                       |
| relative_rank(C, sq)         | Rang vu du cote C (rang 1 = depart des pions)         |
| relative_square(C, sq)       | Case equivalente vue du cote C                        |
| frontmost_sq(C, bb)          | Case la plus avancee du bitmap pour le camp C         |
| more_than_one(bb)            | True si le bitmap a 2+ bits                           |
| slider_blockers(sliders, sq, pinners) | Pieces bloquant un slider vers sq            |
| blockers_for_king(C)         | Pieces clouees (bloqueurs d'attaque sur notre roi)    |

---

## Annexe B : Recapitulatif de toutes les constantes nommees

| Constante            | mg  | eg  |
|----------------------|-----|-----|
| Backward             |   9 |  24 |
| BadOutpost           |  -7 |  36 |
| BishopOnKingRing     |  24 |   0 |
| BishopPawns          |   3 |   7 |
| BishopXRayPawns      |   4 |   5 |
| BlockedPawn[0]       | -11 |  -4 |
| BlockedPawn[1]       |  -3 |   4 |
| CorneredBishop       |  50 |  50 |
| Doubled              |  11 |  56 |
| FlankAttacks         |   8 |   0 |
| Hanging              |  69 |  36 |
| Isolated             |   5 |  15 |
| KnightOnQueen        |  16 |  11 |
| LongDiagonalBishop   |  45 |   0 |
| MinorBehindPawn      |  18 |   3 |
| Outpost[N]           |  56 |  36 |
| Outpost[B]           |  30 |  23 |
| PassedFile           |  11 |   8 |
| PawnlessFlank        |  17 |  95 |
| QueenInfiltration    |  -2 |  14 |
| ReachableOutpost     |  31 |  22 |
| RestrictedPiece      |   7 |   7 |
| RookOnFile[semi]     |  19 |   7 |
| RookOnFile[open]     |  48 |  29 |
| RookOnKingRing       |  16 |   0 |
| RookOnQueenFile      |   6 |  11 |
| SliderOnQueen        |  60 |  18 |
| ThreatByKing         |  24 |  89 |
| ThreatByPawnPush     |  48 |  39 |
| ThreatBySafePawn     | 173 |  94 |
| TrappedRook          |  55 |  13 |
| WeakLever            |   0 |  56 |
| WeakQueen            |  56 |  15 |
| WeakQueenProtection  |  14 |   0 |
| WeakUnopposed        |  13 |  27 |
