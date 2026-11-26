eCalc - Manual de usuario
=========================

1. QUÉ ES
eCalc dibuja circuitos con resistencias, capacitores, inductores y fuentes (AC/DC),
genera el archivo de nodos y calcula el circuito (serie, paralelo o mixto).

2. EMPEZAR
 - Archivo > Nuevo (Ctrl+N) crea un cuadro de edición. Puedes tener varios (pestañas).
 - A la izquierda aparece la barra de componentes:
   Resistencia, Capacitor, Inductor, Fuente AC, Fuente DC, y las herramientas
   Seleccionar y Cable.

3. COLOCAR COMPONENTES
 - Elige un componente y haz clic en el lienzo: se fija en la rejilla con su valor por
   defecto (R = 10 Ω, C = 10 µF, L = 10 mH, Fuentes = 10 V; AC a 60 Hz).
 - Puedes colocar varios seguidos. Termina con clic derecho o Esc.
 - Doble clic sobre un componente (herramienta Seleccionar) para cambiar nombre y valor.
 - Sufijos al escribir valores:
       k = x1.000      m (o M) = x1.000.000      G = x1e9
       u = x1e-6       n = x1e-9                 p = x1e-12
   Ejemplos: 4.7k = 4700 ; 2m = 2.000.000 ; 100u = 0.0001 ; 0.01 = 10 mH.
   Para valores en "milis" escribe el decimal (0.01) o notación científica (1e-2).
   Las unidades al final (Ω, F, H, V, Hz) se ignoran.
 - La fuente AC usa tensión RMS y frecuencia en Hz.

4. UNIR COMPONENTES
 - Herramienta Cable: clic en un terminal y luego en otro. Un terminal puede tener
   varios cables (así se hacen paralelos y mixtos).
 - Terminal rojo hueco = sin conexión. Terminal verde relleno = conectado.
 - Clic sobre un cable lo selecciona; Supr lo borra.
 - Terminal "a" = izquierdo (sin rotar) y "+" en las fuentes; "b" = derecho y "-".

5. EDITAR
 - Clic: seleccionar. Mayús+clic: añadir. Arrastrar en vacío: selección por área.
 - Arrastrar un componente: moverlo (los cables lo siguen).
 - R: rotar 90°. Supr: eliminar. Ctrl+C / Ctrl+X / Ctrl+V / Ctrl+A.

6. ANALIZAR
 - Circuito > Analizar (F5). Se muestran 3 pestañas: Resultados, Archivo de nodos, JSON.
 - Tierra (nodo 0): terminal "b" (-) de la primera fuente colocada.
 - Resultados: tensión de cada nodo, V / I / P de cada componente, impedancia vista por
   cada fuente, potencia entregada, y en AC: Z, Q, S y factor de potencia.
 - Si hay fuentes AC y DC se analizan por separado (superposición).
   En DC el capacitor es abierto y el inductor un corto.
 - Si hay varias fuentes AC con distinta frecuencia, se usa la primera frecuencia.
 - Guardar: .net (nodos), .txt (resultados) y .json.
 - La topología se clasifica como Serie, Paralelo o Mixto.

7. ARCHIVOS
 - Proyecto: .ecalc (JSON). Guardar, Guardar como, Abrir.
 - Versión web: Guardar descarga el archivo; Abrir pide pegar su contenido.

8. HERRAMIENTAS
 - AWG: tabla de calibres 0000-40: diámetro, área, resistencia por km, corriente
   estimada y caída de tensión según longitud, corriente y tensión.
 - Calculadora: expresiones con + - * / ^ ( ), sqrt sin cos tan ln log exp abs,
   par(a,b,...) = resistencias en paralelo, pi, e, ans. Sufijos k M G u n p.

9. LIMITACIONES CONOCIDAS (v0.1)
 - Sin deshacer/rehacer. Cables en ángulo recto automático.
 - Sin transitorios; solo régimen permanente (DC y AC senoidal).
 - Valores en DC menores a ~1e-11 A se muestran como 0 (efecto del cálculo numérico).
