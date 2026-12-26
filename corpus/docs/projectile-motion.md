# Projectile motion

In physics, **projectile motion** describes the motion of an object that is launched into the air and moves under the influence of gravity alone, with air resistance neglected. In this idealized model, the object follows a parabolic path determined by its initial velocity and the constant acceleration due to gravity. The motion can be decomposed into horizontal and vertical components: the horizontal motion occurs at a constant velocity, while the vertical motion experiences uniform acceleration.

This framework, which lies at the heart of classical mechanics, is fundamental to a wide range of applications—from engineering and ballistics to sports science and natural phenomena.

Galileo Galilei showed that the trajectory of a given projectile is parabolic, but the path may also be straight in the special case when the object is thrown directly upward or downward. The study of such motions is called ballistics, and such a trajectory is described as ballistic. The force of mathematical significance that is actively exerted on the object is gravity, which acts downward, thus imparting to the object a downward acceleration towards Earth's center of mass. Due to the object's inertia, no external force is needed to maintain the horizontal velocity component of the object's motion.

Taking other forces into account, such as aerodynamic drag or internal propulsion (such as in a rocket), requires additional analysis. A ballistic missile is a missile only guided during the relatively brief initial powered phase of flight, and whose remaining course is governed by the laws of classical mechanics.

Ballistics () is the science of dynamics that deals with the flight, behavior and effects of projectiles, especially bullets, unguided bombs, rockets, or the like; the science or art of designing and accelerating projectiles so as to achieve a desired performance.

The elementary equations of ballistics neglect nearly every factor except for initial velocity, the launch angle and a gravitational acceleration assumed constant. Practical solutions of a ballistics problem often require considerations of air resistance, cross winds, target motion, acceleration due to gravity varying with height, and in such problems as launching a rocket from one point on the Earth to another, the horizon's distance *vs* curvature R of the Earth (its local speed of rotation $v(lat)=\omega R(lat)$). Detailed mathematical solutions of practical problems typically do not have closed-form solutions, and therefore require numerical methods to address.

## Trajectory in vacuum
In projectile motion, the horizontal motion and the vertical motion are independent of each other; that is, neither motion affects the other. This is the principle of *compound motion* established by Galileo in 1638, and used by him to prove the parabolic form of projectile motion.

A ballistic trajectory is a parabola with homogeneous acceleration, such as in a space ship with constant acceleration in absence of other forces. On Earth the acceleration changes magnitude with altitude as $g(y)=g_0/(1+y/R)^2$ and direction (faraway targets) with latitude/longitude along the trajectory. This causes an elliptic trajectory, which is very close to a parabola on a small scale. However, if an object was thrown and the Earth was suddenly replaced with a black hole of equal mass, it would become obvious that the ballistic trajectory is part of an elliptic orbit around that "black hole", and not a parabola that extends to infinity. At higher speeds the trajectory can also be circular (cosmonautics at LEO?, geostationary satellites at 5$\frac{5}{6}$ R), parabolic or hyperbolic (unless distorted by other objects like the Moon or the Sun).

In this article a *homogeneous* gravitational acceleration $(g=g_0)$ is assumed.

### Acceleration
Since there is acceleration only in the vertical direction, the velocity in the horizontal direction is constant, being equal to $\mathbf{v}_0 \cos\theta$. The vertical motion of the projectile is the motion of a particle during its free fall. Here the acceleration is constant, being equal to g. The components of the acceleration are:
$$
a_x = 0
$$
$a_y = -g$.*

**The y acceleration can also be referred to as the force of the earth* $(-F_g/m)$ *on the object(s) of interest.*

### Velocity
Let the projectile be launched with an initial velocity $\mathbf{v}(0) \equiv \mathbf{v}_0$, which can be expressed as the sum of horizontal and vertical components as follows:
$$
\mathbf{v}_0 = v_{0x}\mathbf{\hat x} + v_{0y}\mathbf{\hat y}
$$
The components $v_{0x}$ and $v_{0y}$ can be found if the initial launch angle θ is known:
$$
v_{0x} = v_0\cos(\theta)
$$
$$
v_{0y} = v_0\sin(\theta)
$$

The horizontal component of the velocity of the object remains unchanged throughout the motion. The vertical component of the velocity changes linearly, because the acceleration due to gravity is constant. The accelerations in the x and y directions can be integrated to solve for the components of velocity at any time t, as follows:
$$
v_x = v_0 \cos(\theta)
$$
$$
v_y = v_0 \sin(\theta) - gt
$$

The magnitude of the velocity (under the Pythagorean theorem, also known as the triangle law):
$$
v = \sqrt{v_x^2 + v_y^2 }
$$

### Displacement

At any time $t$, the projectile's horizontal and vertical displacement are:
$$
x(t) = v_0 t \cos(\theta)
$$
$$
y(t) = v_0 t \sin(\theta) - \frac{1}{2}gt^2
$$
The magnitude of the displacement is:
$$
\Delta r=\sqrt{x^2 + y^2 }
$$

Consider the equations,
$x(t) = v_0 t \cos(\theta)$ and $y(t) = v_0 t\sin(\theta) - \frac{1}{2}gt^2$.
If t is eliminated between these two equations the following equation is obtained:
$$
y = \tan(\theta) \cdot x-\frac{g}{2v^2_{0}\cos^2 \theta} \cdot x^2=\tan\theta \cdot x \left(1-\frac{x}{R}\right).
$$
Here R is the range of a projectile.

Since g, θ, and v0 are constants, the above equation is of the form
$$
y=ax+bx^2
$$
in which a and b are constants. This is the equation of a parabola, so the path is parabolic. The axis of the parabola is vertical.

If the projectile's position (x,y) and launch angle (&theta; or &alpha;) are known, the initial velocity can be found solving for v0 in the afore-mentioned parabolic equation:

$$
v_0 = \sqrt{{x^2 g} \over {x \sin 2\theta - 2y \cos^2\theta}}
$$

### Displacement in polar coordinates
The parabolic trajectory of a projectile can also be expressed in polar coordinates instead of Cartesian coordinates. In this case, the position has the general formula
$$
r( \phi ) = \frac{2v_0^2 \cos^2\theta}{|g|} \left(\tan\theta\sec\phi -\tan\phi\sec\phi \right)
$$
In this equation, the origin is the midpoint of the horizontal range of the projectile, and if the ground is flat, the parabolic arc is plotted in the range $0 \leq \phi \leq \pi$. This expression can be obtained by transforming the Cartesian equation as stated above by $y = r \sin\phi$ and $x = r \cos\phi$.

### Time of flight or total time of the whole journey
The total time t for which the projectile remains in the air is called the time-of-flight. The y-component of the trajectory is
$$
y=y_0 + v_{0y} t -\frac{1}{2} g t^2
$$

After the flight, the projectile returns to the horizontal axis (x-axis), so $y=0$.
$$
y_0 + v_{0y} t - \frac{1}{2} g t^2 = 0
$$
Solving this using the quadratic formula yields
$$
t = \frac{v_{0y} \pm \sqrt{v_{0y}^2 + 2 g y_0}}{g}
$$
Note, we want the positive square root in this instance. Assuming the projectile starts from 0 ($y_0 = 0$) and using $v_{0y} = v_0 \sin (\theta)$, this gives:
$$
t=\frac{2 v_0\sin(\theta)}{g}
$$

Note that we have neglected air resistance on the projectile.

If the starting point is at height y0 with respect to the point of impact, the time of flight is:
$$
t = \frac{d}{v \cos\theta} = \frac{v \sin \theta + \sqrt{(v \sin \theta)^2 + 2gy_0}}{g}
$$

As above, this expression can be reduced (y0 is 0) to

$t = \frac{v\sin{\theta} + \sqrt{(v\sin{\theta})^2}}{g} = \frac{2v\sin{\theta}}{g},$ = $\frac{2v\sin{(45^\circ)}}{|g|} = \frac{\sqrt{2}v}{|g|}$

if θ equals 45°.

If $v_{y0} = 0$ e. g. for an object dropped from (vertical) rest at a height $y_0$ and free-falling under gravity, the time of flight becomes,$t = \sqrt{\frac{2y_0}{g}}$This result is independent of any initial horizontal velocity, as illustrated in the animation above.

### Time of flight to the target's position
As shown above in the **Displacement** section, the horizontal and vertical velocity of a projectile are independent of each other.

Because of this, we can find the time to reach a target using the displacement formula for the horizontal velocity:

$x = v_0 t \cos(\theta)$

$\frac{x}{t}=v_0\cos(\theta)$

$t=\frac{x}{v_0\cos(\theta)}$

This equation will give the total time *t* the projectile must travel for to reach the target's horizontal displacement, neglecting air resistance.

### Maximum height of projectile

The greatest height that the object will reach is known as the peak of the object's motion.
The increase in height will last until $v_y=0$, that is,
$$
0=v_0 \sin(\theta) - gt_h
$$
Time to reach the maximum height(h):
$$
t_h = \frac{v_0 \sin(\theta)}{|g|}
$$
This matches the formula found above (the time of flight) as the maximum height (in a parabola) sits in the middle of its roots. This means the projectile reaches *h* in the middle of the journey, therefore, in half of the time.

For the vertical displacement of the maximum height of the projectile:
$$
h = v_0 t_h \sin(\theta) - \frac{1}{2} gt^2_h
$$
$$
h = \frac{v_0^2 \sin^2(\theta)}{2|g|}
$$
The maximum reachable height is obtained for *&theta;*=90°:
$$
h_{\mathrm{max}} = \frac{v_0^2}{2|g|}
$$

If the projectile's position (x,y) and launch angle (θ) are known, the maximum height can be found by solving for h in the following equation:
$$
h=\frac{(x\tan\theta)^2}{4(x\tan\theta-y)}.
$$

Angle of elevation (φ) at the maximum height is given by:
$$
\phi = \arctan{{\tan\theta\over 2}}
$$

### Relation between horizontal range and maximum height
The relation between the range d on the horizontal plane and the maximum height h reached at $\frac{t_d}{2}$ is:
$$
h = \frac{d\tan\theta}{4}
$$

$h = \frac{v_0^2\sin^2\theta}{2|g|}$
$$
d = \frac{v_0^2\sin2\theta}{|g|}
$$
$\frac{h}{d} = \frac{v_0^2\sin^2\theta}{2|g|}$ × $\frac{g}{v_0^2\sin2\theta}$
$$
\frac{h}{d} = \frac{\sin^2\theta}{4\sin\theta\cos\theta}
$$
$h = \frac{d\tan\theta}{4}$.

If $h = R$
**$\theta = \arctan(4)\approx 76.0^\circ$**

### Maximum distance of projectile

The range and the maximum height of the projectile do not depend upon its mass. Hence range and maximum height are equal for all bodies that are thrown with the same velocity and direction. The horizontal range d of the projectile is the horizontal distance it has traveled when it returns to its initial height ($y=0$).
$$
0 = v_0 t_d \sin(\theta) - \frac{1}{2}gt_d^2
$$

Time to reach ground:
$$
t_d = \frac{2v_0 \sin(\theta)}{|g|}
$$
From the horizontal displacement the maximum distance of the projectile:
$$
d = v_0 t_d \cos(\theta)
$$
so
$$
d = \frac{v_0^2}{|g|}\sin(2\theta).
$$

Note that d has its maximum value when
$$
\sin(2\theta)=1,
$$
which necessarily corresponds to $2\theta=90^\circ$, or $\theta=45^\circ$.

The total horizontal distance (d) traveled.

$$
d = \frac{v \cos \theta}{|g|} \left( v \sin \theta + \sqrt{(v \sin \theta)^2 + 2gy_0} \right)
$$

When the surface is flat (initial height of the object is zero), the distance traveled:

$$
d = \frac{v^2 \sin(2 \theta)}{|g|}
$$

Thus the maximum distance is obtained if θ is 45 degrees. This distance is:

$$
d_{\mathrm{max}} = \frac{v^2}{|g|}
$$

### Application of the work energy theorem
According to the work-energy theorem the vertical component of velocity is:
$$
v_y^2 = (v_0 \sin \theta)^2-2gy
$$

These formulae ignore aerodynamic drag and also assume that the landing area is at uniform height 0.

### Angle of reach
The "angle of reach" is the angle (θ) at which a projectile must be launched in order to go a distance d, given the initial velocity v.

$$
\sin(2\theta) = \frac{gd}{v^2}
$$
There are two solutions:
$\theta = \frac{1}{2} \arcsin \left( \frac{gd}{v^2} \right)$ (shallow trajectory)
and because $\sin(2\theta) = \cos (2\theta - 90^\circ )$,

$\theta = 45^\circ + \frac{1}{2} \arccos \left( \frac{gd}{v^2} \right)$ (steep trajectory)

### Angle θ required to hit coordinate (x, y)

To hit a target at range x and altitude y when fired from (0,0) and with initial speed v, the required angle(s) of launch θ are:

$$
\theta = \arctan{\left(\frac{v^2\pm\sqrt{v^4-g(gx^2+2yv^2)}}{gx}\right)}
$$

The two roots of the equation correspond to the two possible launch angles, so long as they aren't imaginary, in which case the initial speed is not great enough to reach the point (x,y) selected. This formula allows one to find the angle of launch needed without the restriction of $y= 0$.

One can also ask what launch angle allows the lowest possible launch velocity. This occurs when the two solutions above are equal, implying that the quantity under the square root sign is zero. This, tan θ = v2/gx, requires solving a quadratic equation for $v^2$, and we find
$$
v^2/g = (2gy\pm g\sqrt{4y^2+4(1x)^2})/2g = y\pm\sqrt{y^2+x^2}.
$$
This gives
$$
\theta=\arctan\left(y/x+\sqrt{y^2/x^2+1}\right).
$$

If we denote the angle whose tangent is  by , then
$\tan\theta=\frac{\sin\alpha+1}{\cos\alpha},$ its reciprocal:
$$
\tan(\pi/2-\theta)=\frac{\cos\alpha}{\sin\alpha+1},
$$
$$
\cos^2(\pi/2-\theta)=\frac 12(\sin\alpha+1)
$$
$$
2\cos^2(\pi/2-\theta)-1=\cos(\pi/2-\alpha)
$$
This implies
$$
\theta = \pi/2 - \frac 12(\pi/2-\alpha).
$$

In other words, the launch should be at the angle $(\pi/2 + \alpha)/2$ halfway between the target and zenith (vector opposite to gravity).

### Total Path Length of the Trajectory
The length of the parabolic arc traced by a projectile, L, given that the height of launch and landing is the same (there is no air resistance), is given by the formula:

$$
L = \frac{v_0^2}{2g} \left( 2\sin\theta + \cos^2\theta\cdot\ln \frac{1 + \sin\theta}{1 - \sin\theta} \right) = \frac{v_0^2}{g} \left( \sin\theta + \cos^2\theta\cdot\tanh^{-1}(\sin\theta) \right)
$$

where $v_0$ is the initial velocity, $\theta$ is the launch angle and $g$ is the acceleration due to gravity as a positive value. The expression can be obtained by evaluating the arc length integral for the height-distance parabola between the bounds *initial* and *final* displacement (i.e. between 0 and the horizontal range of the projectile) such that:

$$
L = \int_{0}^{\mathrm{range}} \sqrt{1 + \left ( \frac{\mathrm{d}y}{\mathrm{d}x} \right )^2}\,\mathrm{d}x = \int_{0}^{v_0^2 \sin(2\theta)/g} \sqrt{1+\left (\tan\theta -{g\over {v_0^2 \cos^2\theta}}x\right)^2}\,\mathrm{d}x .
$$

If the time-of-flight is *t*,
$$
L = \int_{0}^{t} \sqrt{v_x^2 + v_y^2}\,\mathrm{d}t = \int_{0}^{2v_0\sin\theta/g} \sqrt{(gt)^2-2gv_0\sin\theta t+v_0^2}\,\mathrm{d}t.
$$

## Trajectory in air

Air resistance creates a force that (for symmetric projectiles) is always directed against the direction of motion in the surrounding medium and has a magnitude that depends on the absolute speed: $\mathbf{F_{air}} = -f(v)\cdot\mathbf{\hat v}$. The speed-dependence of the friction force is linear ($f(v) \propto v$) at very low speeds (Stokes drag) and quadratic ($f(v) \propto v^2$) at large speeds (Newton drag). The transition between these behaviours is determined by the Reynolds number, which depends on object speed and size, density $\rho$ and dynamic viscosity $\eta$ of the medium. For Reynolds numbers below about 1 the dependence is linear, above 1000 (turbulent flow) it becomes quadratic. In air, which has a kinematic viscosity $\eta/\rho$ around 0.15&nbsp;cm2/s, this means that the drag force becomes quadratic in *v* when the product of object speed and diameter is more than about 0.015 m2/s, which is typically the case for projectiles.
- Stokes drag: $\mathbf{F_{air}} = -k_{\mathrm{Stokes}}\cdot\mathbf{v}\qquad$ (for $Re\lesssim 1$)
- Newton drag: $\mathbf{F_{air}} = -k\,|\mathbf{v}|\cdot\mathbf{v}\qquad$ (for $Re\gtrsim 1000$)

The free body diagram on the right is for a projectile that experiences air resistance and the effects of gravity. Here, air resistance is assumed to be in the direction opposite of the projectile's velocity: $\mathbf{F_{\mathrm{air}}} = -f(v)\cdot\mathbf{\hat v}$

### Trajectory of a projectile with Stokes drag
Stokes drag, where $\mathbf{F_{air}} \propto \mathbf{v}$, only applies at very low speed in air, and is thus not the typical case for projectiles. However, the linear dependence of $F_\mathrm{air}$ on $v$ causes a very simple differential equation of motion
$$
\frac{\mathrm{d}}{\mathrm{d}t}\begin{pmatrix}v_x \\ v_y\end{pmatrix} = \begin{pmatrix}-\mu\,v_x \\ -g-\mu\,v_y\end{pmatrix}
$$
in which the 2 cartesian components become completely independent, and it is thus easier to solve. Here, $v_0$,$v_x$ and $v_y$ will be used to denote the initial velocity, the velocity along the direction of x and the velocity along the direction of y, respectively. The mass of the projectile will be denoted by m, and $\mu:=k/m$. For the derivation only the case where $0^o \le \theta \le 180^o$ is considered. Again, the projectile is fired from the origin (0,0).

The relationships that represent the motion of the particle are derived by Newton's second law, both in the x and y directions.
In the x direction $\Sigma F = -kv_x = ma_x$ and in the y direction $\Sigma F = -kv_y - mg = ma_y$.

This implies that:

$a_x = -\mu v_x = \frac{\mathrm{d}v_x}{\mathrm{d}t}$ (1),

and

$a_y = -\mu v_y - g = \frac{\mathrm{d}v_y}{\mathrm{d}t}$ (2)

Solving (1) is an elementary differential equation, thus the steps leading to a unique solution for vx and, subsequently, x will not be enumerated. Given the initial conditions $v_x = v_{x0}$ (where vx0 is understood to be the x component of the initial velocity) and $x=0$ for $t=0$:

$v_x = v_{x0} e^{-\mu t}$ (1a)

$x(t) = \frac{v_{x0}}{\mu}\left(1-e^{-\mu t}\right)$ (1b)

While (1) is solved much in the same way, (2) is of distinct interest because of its non-homogeneous nature. Hence, we will be extensively solving (2). Note that in this case the initial conditions are used $v_y=v_{y0}$ and $y=0$ when $t=0$.

$\frac{\mathrm{d}v_y}{\mathrm{d}t} = -\mu v_y - g$ (2)

$\frac{\mathrm{d}v_y}{\mathrm{d}t} + \mu v_y = - g$ (2a)

This first order, linear, non-homogeneous differential equation may be solved a number of ways; however, in this instance, it will be quicker to approach the solution via an integrating factor $e^{\int \mu \,\mathrm{d}t}$.

$e^{\mu t}(\frac{\mathrm{d}v_y}{\mathrm{d}t} + \mu v_y) = e^{\mu t}(-g)$ (2c)

$(e^{\mu t}v_y)^\prime = e^{\mu t}(-g)$ (2d)

$\int{(e^{\mu t}v_y)^\prime \,\mathrm{d}t} = e^{\mu t}v_y = \int{ e^{\mu t}(-g) \,\mathrm{d}t}$ (2e)

$e^{\mu t}v_y = \frac{1}{\mu} e^{\mu t}(-g) + C$(2f)

$v_y = \frac{-g}{\mu} + Ce^{-\mu t}$ (2g)

And by integration we find:

$y = -\frac{g}{\mu}t - \frac{1}{\mu}(v_{y0} + \frac{g}{\mu})e^{-\mu t} + C$ (3)

Solving for our initial conditions:

$v_y(t) = -\frac{g}{\mu} + (v_{y0} + \frac{g}{\mu})e^{-\mu t}$ (2h)

$y(t) = -\frac{g}{\mu}t - \frac{1}{\mu}(v_{y0} + \frac{g}{\mu})e^{-\mu t} + \frac{1}{\mu}(v_{y0} + \frac{g}{\mu})$ (3a)

With a bit of algebra to simplify (3a):

$y(t) = -\frac{g}{\mu} t + \frac{1}{\mu} \left(v_{y0} + \frac{g}{\mu} \right) (1 - e^{-\mu t} )$ (3b)

The total time of the journey in the presence of air resistance (more specifically, when $F_{air}=-kv$) can be calculated by the same strategy as above, namely, we solve the equation $y(t)=0$. While in the case of zero air resistance this equation can be solved elementarily, here we shall need the Lambert W function. The equation
$y(t)= -\frac{g}{\mu}t + \frac{1}{\mu}(v_{y0} + \frac{g}{\mu})(1 - e^{-\mu t}) = 0$
is of the form $c_1t+c_2+c_3e^{c_4t}=0$, and such an equation can be transformed into an equation solvable by the $W$ function (see an example of such a transformation here). Some algebra shows that the total time of flight, in closed form, is given as

$$
t=\frac{1}{\mu} \left(1+ \frac{\mu}{g} v_{y0} + W\bigl(-(1+ \frac{\mu}{g} v_{y0}) e^{-(1+ \frac{\mu}{g} v_{y0})} \bigr)\right)
$$

### Trajectory of a projectile with Newton drag

The most typical case of air resistance, in case of Reynolds numbers above about 1000, is Newton drag with a drag force proportional to the speed squared, $F_{\mathrm{air}} = -k v^2$. In air, which has a kinematic viscosity around  0.15&nbsp;cm2/s, this means that the product of object speed and diameter must be more than about 0.015 m2/s.

Unfortunately, the equations of motion can ***not*** be easily solved analytically for this case. Therefore, a numerical solution will be examined.

The following assumptions are made:
- Constant gravitational acceleration $g$
- Air resistance is given by the following drag formula,
$$
\mathbf{F_D} = -\tfrac{1}{2} c \rho A\, v\,\mathbf{v}
$$

Where:

- *FD* is the drag force,
- *c* is the drag coefficient,
- ρ is the air density,
- *A* is the cross sectional area of the projectile. Again $\mu=k/m :=$ $c\rho A/(2m)$ $= c \rho/(2\rho_p l)$. Compare this with theory/practice of the ballistic coefficient.

#### Special cases
Even though the general case of a projectile with Newton drag cannot be solved analytically, some special cases can. Here we denote the terminal velocity in free-fall as $v_\infty=\sqrt{g/\mu}$ and the characteristic *settling time* constant $t_f\equiv1/(v_\infty \mu) =1/\sqrt{g\mu}$. (Dimension of $g$ [m/s2], $\mu$ [1/m])
- Near-horizontal motion: In case the motion is almost horizontal, $|v_x|\gg|v_y|$, such as a flying bullet. The vertical velocity component has very little influence on the horizontal motion. In this case:
$$
\dot{v}_x(t) = -\mu\,v_x^2(t)
$$
$$
v_x(t) = \frac{1}{1/v_{x,0}+\mu\,t}
$$
$$
x(t) = \frac{1}{\mu}\ln(1+\mu\,v_{x,0}\cdot t)
$$
The same pattern applies for motion with friction along a line in any direction, when gravity is negligible (relatively small $g$). It also applies when vertical motion is prevented, such as for a moving car with its engine off.

- Vertical motion upward:
$$
\dot{v}_y(t) = -g-\mu\,v_y^2(t)
$$
$$
v_y(t) = v_\infty \tan\frac{t_{\mathrm{peak}}-t}{t_f}
$$
$$
y(t) = y_{\mathrm{peak}} + \frac{1}{\mu} \ln \bigl(\cos\frac{t_\mathrm{peak}-t}{t_f} \bigr)
$$
Here
$v_\infty \equiv\sqrt{\frac{g}{\mu}}$ and $t_f=\frac{1}{\sqrt{\mu g}},$
$$
t_{\mathrm{peak}} \equiv t_f \arctan{\frac{v_{y,0}}{v_\infty}} = \frac{1}{\sqrt{\mu g}} \arctan{\left(\sqrt\frac{\mu}{g}v_{y,0}\right)},
$$
and
$$
y_{\mathrm{peak}} \equiv -\frac{1}{\mu}\ln{\cos{\frac{t_\mathrm{peak}}{t_f}}} = \frac{1}{2\mu} \ln{ \bigl(1+\frac{\mu}{g} v_{y,0}^2 \bigr)}
$$
where $v_{y,0}$ is the initial upward velocity at $t = 0$ and the initial position is $y(0) = 0$.
A projectile cannot rise longer than $t_\mathrm{rise}=\frac{\pi}{2}t_f$  in the vertical direction, when it reaches the peak (0 m, ypeak) at 0 m/s.

- Vertical motion downward:
$$
\dot{v}_y(t) = -g+\mu\,v_y^2(t)
$$
$$
v_y(t) = -v_\infty \tanh\frac{t-t_{\mathrm{peak}}}{t_f}
$$
$y(t) = y_{\mathrm{peak}} - \frac{1}{\mu} \ln(\cosh\biggl(\frac{t-t_\mathrm{peak}}{t_f}\biggr))$ With *hyperbolic* functions
After a time $t_f$ at y=0, the projectile reaches almost terminal velocity $-v_\infty$.

#### Numerical solution
A projectile motion with drag can be computed generically by numerical integration of the ordinary differential equation, for instance by applying a reduction to a first-order system. The equation to be solved is

$$
\frac{\mathrm{d}}{\mathrm{d}t}\begin{pmatrix}x \\ y \\ v_x \\ v_y\end{pmatrix} = \begin{pmatrix}v_x \\ v_y \\ -\mu\,v_x\sqrt{v_x^2+v_y^2} \\ -g-\mu\,v_y\sqrt{v_x^2+v_y^2}\end{pmatrix}
$$

This approach also allows to add the effects of speed-dependent drag coefficient, altitude-dependent air density (in product $c(v)\rho(y)$) and position-dependent gravity field $g(y)=g_0/(1+y/R)^2$ (when $y \ll R: g \lesssim g_0/(1+2y/R) \approx g_0(1-2y/R)$, is linear decrease).

## Lofted trajectory

A special case of a ballistic trajectory for a rocket is a lofted trajectory, a trajectory with an apogee greater than the minimum-energy trajectory to the same range. In other words, the rocket travels higher and by doing so it uses more energy to get to the same landing point. This may be done for various reasons such as increasing distance to the horizon to give greater viewing/communication range or for changing the angle with which a missile will impact on landing. Lofted trajectories are sometimes used in both missile rocketry and in spaceflight.

## Projectile motion on a planetary scale

When a projectile travels a range that is significant compared to the Earth's radius, the curvature of the Earth and the non-uniform Earth's gravity have to be considered. This is, for example, the case with spacecraft and intercontinental missiles. The trajectory then generalizes (without air resistance) from a parabola to a Kepler-ellipse with one focus at the center of the Earth (shown in fig. 3). The projectile motion then follows Kepler's laws of planetary motion.

The trajectory's parameters have to be adapted from the values of a uniform gravity field stated above. The Earth radius is taken as R, and g as the standard surface gravity. Let $\tilde v:=v/\sqrt{Rg}$ be the launch velocity relative to the first cosmic velocity (the velocity required for a circular orbit).

Total range d between launch and impact:
$d = \frac{v^2 \sin(2 \theta)}{g} \Big/ \sqrt{1-\left(2-\tilde v^2\right)\tilde v^2\cos^2\theta}$     (where launch angle  $\theta=\tfrac12\arccos\left(\tilde v^2/(2-\tilde v^2)\right)$)
Maximum range of a projectile for optimum launch angle θ=45o:
$d_{\mathrm{max}} = \frac{v^2}{g} \big/ \left(1-\tfrac12\tilde v^2\right)$ &nbsp;&nbsp;&nbsp;&nbsp;&nbsp; with $v<\sqrt{Rg}$, the first cosmic velocity
Maximum height of a projectile above the planetary surface:
$$
h = \frac{v^2 \sin^2\theta}{g} \Big/ \left(1-\tilde v^2+\sqrt{1-\left(2-\tilde v^2\right)\tilde v^2\cos^2\theta}\right)
$$
Maximum height of a projectile for vertical launch ($\theta=90^\circ$):
$h_{\mathrm{max}} = \frac{v^2}{2g} \big/ \left(1-\tfrac12\tilde v^2\right)$ &nbsp;&nbsp;&nbsp;&nbsp;&nbsp; with $v<\sqrt{2Rg}$, the second cosmic velocity or escape velocity,
Time of flight:
$$
t = \frac{2v\sin\theta}{g} \cdot \frac{1}{2-\tilde v^2} \left(1 + \frac{1}{\sqrt{2-\tilde v^2}\,\tilde v\sin\theta}\arcsin\frac{\sqrt{2-\tilde v^2}\,\tilde v\sin\theta}{\sqrt{1-\left(2-\tilde v^2\right)\tilde v^2\cos^2\theta}}\right)
$$
