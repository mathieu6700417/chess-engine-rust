# Génération de Coups

## Modes de génération

Le moteur peut générer différents sous-ensembles de coups selon le contexte :

| Mode | Coups générés | Utilisé quand |
|------|--------------|---------------|
| CAPTURES | Prises + promotions dame | Quiescence, ProbCut |
| QUIETS | Non-prises + sous-promotions | Recherche principale |
| EVASIONS | Coups sortant d'un échec | Position en échec |
| NON_EVASIONS | Tous les pseudo-légaux | Recherche principale hors échec |
| LEGAL | Pseudo-légaux filtrés | Comptage, racine |

## Pseudo-légal vs légal

Un coup **pseudo-légal** respecte les règles de déplacement mais peut laisser le roi en échec. Un coup **légal** est un pseudo-légal qui ne laisse pas le roi exposé.

La génération produit des coups pseudo-légaux. La légalité n'est vérifiée que quand nécessaire (avant de jouer le coup), et seulement pour les coups qui pourraient être illégaux :
- Coups du roi (peut aller sur une case attaquée).
- Coups de pièces clouées (peuvent exposer le roi).
- En passant (peut découvrir une attaque horizontale sur le roi).

Les coups de pièces non clouées qui ne sont pas le roi sont toujours légaux si pseudo-légaux.

## Pions

### Poussées

Pour calculer toutes les poussées simples blanches en une opération :
```
poussées = décalage_nord(bitboard_pions_blancs_pas_en_rang7) AND cases_vides
```

Pour les doubles poussées (depuis la rangée 2 pour les blancs) :
```
doubles = décalage_nord(poussées AND rang3) AND cases_vides
```

### Captures

```
captures_droite = décalage_nord_est(pions_pas_en_rang7) AND pièces_ennemies
captures_gauche = décalage_nord_ouest(pions_pas_en_rang7) AND pièces_ennemies
```

### Promotions

Pions en rangée 7 (pour les blancs) :
```
promo_avant = décalage_nord(pions_en_rang7) AND cases_vides
promo_droite = décalage_nord_est(pions_en_rang7) AND pièces_ennemies
promo_gauche = décalage_nord_ouest(pions_en_rang7) AND pièces_ennemies
```

Chaque promotion génère 4 coups (dame, tour, fou, cavalier) en mode CAPTURES ou QUIETS. En mode CAPTURES, seule la promotion dame est générée (les sous-promotions sont dans QUIETS).

### En passant

Si une case d'en passant est active :
```
attaquants_ep = pions_pas_en_rang7 AND attaques_pion(case_ep, couleur_ennemie)
```
Chaque pion attaquant génère un coup EN_PASSANT.

## Pièces non-pion

Pour chaque type de pièce (cavalier, fou, tour, dame, roi) :
```
pour chaque pièce P de ce type et de la bonne couleur :
    attaques = attaques_de(P, case_P, occupation)    // magic bitboard pour pièces glissantes
    destinations = attaques AND cible                  // cible dépend du mode de génération
    pour chaque case D dans destinations :
        générer le coup (case_P → D)
```

La **cible** varie selon le mode :
- CAPTURES : cases occupées par l'ennemi
- QUIETS : cases vides
- NON_EVASIONS : tout sauf les pièces amies
- EVASIONS : cases entre le roi et l'attaquant (interposition) + case de l'attaquant (capture)

## Roque

Conditions pour générer un roque :
1. Le droit de roque existe encore pour ce côté.
2. Les cases entre le roi et la tour sont toutes vides (`castlingPath`).
3. Le roi n'est pas en échec.
4. Le mode de génération est QUIETS ou NON_EVASIONS.

Le coup est encodé comme CASTLING avec source = case du roi, destination = case de la tour (convention interne, y compris Chess960).

## Évasions (en échec)

En **simple échec** :
- Le roi peut se déplacer vers une case non attaquée.
- Une pièce peut capturer l'attaquant.
- Une pièce peut s'interposer entre l'attaquant et le roi (seulement pour les pièces glissantes).

En **double échec** (deux pièces donnent échec) :
- Seul le roi peut bouger. Aucun autre coup n'est généré.

## ExtMove : coup avec score

Chaque coup généré est accompagné d'un champ `value` (entier) utilisé pour le tri. Ce champ est rempli plus tard par le MovePicker lors du scoring des coups.
