# Eclipse

ANISE represents the eclipsing body $E$ and the light source $L$ as disks
on the observer's sky, with $E$ in front of $L$. The model assumes spherical
bodies and measures area in the plane of angular coordinates. Let $C$ be the
fraction of the source disk covered.
Then `Occultation.percentage` is $100 C$, `factor()` is $C$, and the visible
fraction is $P=1-C$.

## Apparent disks

![Directions and tangent rays seen by the observer](https://nyxspace.com/assets/figures/eclipse.png)

In the figure, $\mathbf r_E$ points from the observer to $E$ and $\mathbf r_L$
from $L$ to the observer. Use the same axes and epoch for both vectors.
The radius to a limb point is perpendicular to the tangent ray. With mean
equatorial radii $R_E,R_L$, the resulting right triangles give the angular
radii in radians

$$
a = r_E' = \arcsin\left(\min\left(1,\frac{R_E}{\|\mathbf r_E\|}\right)\right),
\qquad
b = r_L' = \arcsin\left(\min\left(1,\frac{R_L}{\|\mathbf r_L\|}\right)\right).
$$

At or inside a body's surface ANISE uses $\pi/2$ for that radius. For nonzero
center distances, the angle between the sight lines is

$$
d = d' = \arccos\left(\operatorname{clamp}\left(
-\frac{\mathbf r_E\cdot\mathbf r_L}{\|\mathbf r_E\|\,\|\mathbf r_L\|},-1,1
\right)\right).
$$

The minus sign reverses the direction of $\mathbf r_L$. Reversing both
vectors, as in `Almanac::occultation`, leaves the dot product unchanged.

## Contact and containment

For $b>0$, divide the overlap area by the source area $\pi b^2$.
Compare the distances to the closest and farthest points on the center line.

- If $d\ge a+b$, the disks share at most one point, so $C=0$.
- If $d+b\le a$, even the far edge of the source is covered, so $C=1$.
- If $d+a\le b$, the whole front disk lies on the source, so $C=a^2/b^2$.

The last two cases agree for coincident equal disks. In particular, $d=0$
never requires division by $d$. Applying the annular formula at external
contact would give $C=4$ for $a=0.5$, $b=0.25$ and $d=0.75$.

## Partial overlap

Only $|a-b|<d<a+b$ remains. For the [intersection of the two circles](https://mathworld.wolfram.com/Circle-CircleIntersection.html),
put the centers at $(0,0)$ and $(d,0)$.
The two intersection points $(d_1,\pm h)$ define a common chord.
Measure $d_2=d-d_1$ from the second center towards the first. These are
**signed** distances. A chord can lie beyond either center.

$$
d_1^2+h^2=a^2,\qquad d_2^2+h^2=b^2.
$$

Subtract and use $d_1+d_2=d$ to get
$(d_1-d_2)d=a^2-b^2$. Factoring the difference of squares gives

$$
\Delta=\frac{(a-b)(a+b)}{d},\qquad
d_1=\frac{d+\Delta}{2},\qquad d_2=\frac{d-\Delta}{2}.
$$

The lens consists of the part of the first disk to the right of the chord
and the part of the second disk to its left. For either part, take the
positive axis towards the other center. Integrate the strip height from
the chord at $x$ to the limb at $r$. Substitute $u=r\cos t$ and let
$\theta=\arccos(x/r)$.

$$
\begin{aligned}
A(r,x)
  &= \int_x^r 2\sqrt{r^2-u^2}\,du \\
  &= 2r^2\int_0^\theta \sin^2 t\,dt \\
  &= r^2\left(\theta-\tfrac12\sin(2\theta)\right).
\end{aligned}
$$

This includes segments larger than a semicircle when $x<0$.
Since $r^2\sin\theta\cos\theta=x\sqrt{r^2-x^2}$, the expression is
equivalent to the usual [circular segment](https://mathworld.wolfram.com/CircularSegment.html)
formula. Evaluating both terms from one angle avoids separately rounding
a square root near contact. Use $A=0$ for $x\ge r$ and $A=\pi r^2$
for $x\le-r$.

$$
C=\frac{A(a,d_1)+A(b,d_2)}{\pi b^2}.
$$

ANISE bounds this ratio to $[0,1]$ before converting to percent. Rounding
the apparent angles can place a physical contact just inside or outside the
partial overlap interval, so the limiting areas must agree on both sides.

## Checks

At external contact $(d_1,d_2)$ approaches $(a,b)$, so both segments vanish.
At internal contact with $a>b$ the distances approach $(a,-b)$, giving
the entire source. For $a<b$ they approach $(-a,b)$, giving the entire
front disk. When $a=b$ and $d$ tends to zero, the two half disks give $C=1$.

For fixed radii, the integral gives $\partial A/\partial x=-2h$ at the
common chord. Both segments have the same height and $d_1+d_2=d$, so

$$
C'(d)=-\frac{2h}{\pi b^2}.
$$

Coverage therefore decreases throughout partial overlap. For equal disks
one radius apart, both angles are $\pi/3$ and $C=2/3-\sqrt{3}/(2\pi)$.

## Point source

If the source radius in kilometers is below `f64::EPSILON`, ANISE tests
the line of sight (Vallado, 4th ed., Algorithm 35, p. 308). Identical
observer and observed states are unobstructed. Otherwise let $\mathbf r_1$
and $\mathbf r_2$ be their positions in the frame of $E$, with the observed
point first. Minimize the squared distance to the center along
$\mathbf p(t)=\mathbf r_1+t(\mathbf r_2-\mathbf r_1)$.
Setting $\mathbf p(t)\cdot(\mathbf r_2-\mathbf r_1)=0$ gives

$$
\tau=\frac{\|\mathbf r_1\|^2-\mathbf r_1\cdot\mathbf r_2}
               {\|\mathbf r_2-\mathbf r_1\|^2}.
$$

For distinct positions the ray is blocked if $0\le\tau\le1$ and

$$
\|\mathbf p(\tau)\|^2
=(1-\tau)\|\mathbf r_1\|^2+\tau\,\mathbf r_1\cdot\mathbf r_2
\le R_E^2.
$$

Thus a tangent ray is blocked. A finite source at external contact still
has its entire area visible.
