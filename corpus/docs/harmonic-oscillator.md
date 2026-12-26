# Harmonic oscillator

In classical mechanics, a **harmonic oscillator** is a system that, when displaced from its equilibrium position, experiences a restoring force $F$ that is proportional to the displacement $x$:
$\vec F = -k \vec x,$
where *k* is a positive constant.

The harmonic oscillator model is important in physics, because any mass subject to a force in stable equilibrium acts as a harmonic oscillator for small vibrations. Harmonic oscillators occur widely in nature and are exploited in many manmade devices, such as clocks and radio circuits.

If *F* is the only force acting on the system, the system is called a **simple harmonic oscillator**, and it undergoes simple harmonic motion: sinusoidal oscillations about the equilibrium point, with a constant amplitude and a constant frequency (which does not depend on the amplitude).

If a frictional force (damping) proportional to the velocity is also present, the harmonic oscillator is described as a **damped oscillator**. Depending on the friction coefficient, the system can:
- Oscillate with a frequency lower than in the undamped case, and an amplitude decreasing with time (underdamped oscillator).
- Decay to the equilibrium position, without oscillations (overdamped oscillator).

The boundary solution between an underdamped oscillator and an overdamped oscillator occurs at a particular value of the friction coefficient and is called critically damped.

If an external time-dependent force is present, the harmonic oscillator is described as a *driven oscillator*.

Mechanical examples include pendulums (with small angles of displacement), masses connected to springs, and acoustical systems. Other analogous systems include electrical harmonic oscillators such as RLC circuits. They are the source of virtually all sinusoidal vibrations and waves.

## Simple harmonic oscillator

A simple harmonic oscillator is an oscillator that is neither driven nor damped. It consists of a mass $m$, which experiences a force $F$, which pulls the mass in the direction of the point $x=0$ and depends only on the position $x$ of the mass and a constant $k$. Balance of forces (Newton's second law) for the system is
$F = m a = m \frac{\mathrm{d}^2x}{\mathrm{d}t^2} = m\ddot{x} = -k x.$

Solving this differential equation, we find that the motion is described by the function
$x(t) = A \sin(\omega t + \varphi),$
where
$\omega = \sqrt{\frac k m}.$

The motion is periodic, repeating itself in a sinusoidal fashion with constant amplitude *A*. In addition to its amplitude, the motion of a simple harmonic oscillator is characterized by its period $T = 2\pi/\omega$, the time for a single oscillation or its frequency $f=1/T$, the number of cycles per unit time. The position at a given time *t* also depends on the phase $\varphi$, which determines the starting point on the sine wave. The period and frequency are determined by the size of the mass *m* and the force constant *k*, while the amplitude and phase are determined by the starting position and velocity.

The velocity and acceleration of a simple harmonic oscillator oscillate with the same frequency as the position, but with shifted phases.  The velocity is maximal for zero displacement, while the acceleration is in the direction opposite to the displacement.

The potential energy stored in a simple harmonic oscillator for displacement *x* is
$U = \tfrac 1 2 kx^2.$

## Damped harmonic oscillator

In real oscillators, friction, or damping, slows the motion of the system. The velocity decreases in proportion to the acting frictional force. While in a simple undriven harmonic oscillator the only force acting on the mass is the restoring force, in a damped harmonic oscillator there is in addition a frictional force which is always in a direction to oppose the motion. In many vibrating systems the frictional force *F*f can be modeled as being proportional to the velocity *v* of the object: , where *c* is called the *viscous damping coefficient*.

The balance of forces (Newton's second law) for damped harmonic oscillators is then
$F = - kx - c\frac{\mathrm{d}x}{\mathrm{d}t} = m \frac{\mathrm{d}^2x}{\mathrm{d}t^2},$
which can be rewritten into the form
$\frac{\mathrm{d}^2x}{\mathrm{d}t^2} + 2\zeta\omega_0\frac{\mathrm{d}x}{\mathrm{d}t} + \omega_0^2 x = 0,$
where
- $\omega_0 = \sqrt{\frac k m}$ is called the "undamped angular frequency of the oscillator",
- $\zeta = \frac{c}{2\sqrt{mk}}$ is called the "damping ratio".

The value of the damping ratio *ζ* critically determines the behavior of the system. A damped harmonic oscillator can be:
- *Overdamped* (*ζ* > 1): The system returns (exponentially decays) to steady state without oscillating.  Larger values of the damping ratio *ζ* return to equilibrium more slowly.
- *Critically damped* (*ζ* = 1):  The system returns to steady state as quickly as possible without oscillating (although overshoot can occur if the initial velocity is nonzero).  This is often desired for the damping of systems such as doors.
- *Underdamped* (*ζ* 1 and *c*2

$q_t (\tau) = \begin{cases}
 e^{-\zeta\tau} \left( c_1 e^{\tau \sqrt{\zeta^2 - 1}} + c_2 e^{- \tau \sqrt{\zeta^2 - 1}} \right) & \zeta > 1 \text{ (overdamping)} \\
 e^{-\zeta\tau} (c_1+c_2 \tau) = e^{-\tau}(c_1+c_2 \tau) & \zeta = 1 \text{ (critical damping)} \\
 e^{-\zeta \tau} \left[ c_1 \cos \left(\sqrt{1-\zeta^2} \tau\right) + c_2 \sin\left(\sqrt{1-\zeta^2} \tau\right) \right] & \zeta < 1 \text{ (underdamping)}
\end{cases}$

The transient solution is independent of the forcing function.

### Steady-state solution
Apply the "complex variables method" by solving the auxiliary equation below and then finding the real part of its solution:
$\frac{\mathrm{d}^2 q}{\mathrm{d}\tau^2} + 2 \zeta \frac{\mathrm{d}q}{\mathrm{d}\tau} + q = \cos(\omega \tau) + i\sin(\omega \tau) = e^{ i \omega \tau}.$

Supposing the solution is of the form
$q_s(\tau) = A e^{i (\omega \tau + \varphi) }.$

Its derivatives from zeroth to second order are
$q_s = A e^{i (\omega \tau + \varphi) }, \quad
\frac{\mathrm{d}q_s}{\mathrm{d} \tau} = i \omega A e^{i (\omega \tau + \varphi) }, \quad
\frac{\mathrm{d}^2 q_s}{\mathrm{d} \tau^2} = -\omega^2 A e^{i (\omega \tau + \varphi) } .$

Substituting these quantities into the differential equation gives
$-\omega^2 A e^{i (\omega \tau + \varphi)} + 2 \zeta i \omega A e^{i(\omega \tau + \varphi)} + A e^{i(\omega \tau + \varphi)} = (-\omega^2 A + 2 \zeta i \omega A + A) e^{i (\omega \tau + \varphi)} = e^{i \omega \tau}.$

Dividing by the exponential term on the left results in
$-\omega^2 A + 2 \zeta i \omega A + A = e^{-i \varphi} = \cos\varphi - i \sin\varphi.$

Equating the real and imaginary parts results in two independent equations
$A (1 - \omega^2) = \cos\varphi, \quad 2 \zeta \omega A = -\sin\varphi.$

#### Amplitude part

Squaring both equations and adding them together gives
$\left. \begin{aligned}
 A^2 (1-\omega^2)^2 &= \cos^2\varphi \\
 (2 \zeta \omega A)^2 &= \sin^2\varphi
\end{aligned} \right\}
\Rightarrow A^2[(1 - \omega^2)^2 + (2 \zeta \omega)^2] = 1.$

Therefore,
$A = A(\zeta, \omega) = \sgn \left( \frac{-\sin\varphi}{2 \zeta \omega} \right) \frac{1}{\sqrt{(1 - \omega^2)^2 + (2 \zeta \omega)^2}}.$

Compare this result with the theory section on resonance, as well as the "magnitude part" of the RLC circuit. This amplitude function is particularly important in the analysis and understanding of the frequency response of second-order systems.

#### Phase part
To solve for , divide both equations to get
$\tan\varphi = -\frac{2 \zeta \omega}{1 - \omega^2} = \frac{2 \zeta \omega}{\omega^2 - 1}~~ \implies ~~ \varphi \equiv \varphi(\zeta, \omega) = \arctan \left( \frac{2 \zeta \omega}{\omega^2 - 1} \right ) + n\pi.$

This phase function is particularly important in the analysis and understanding of the frequency response of second-order systems.

### Full solution
Combining the amplitude and phase portions results in the steady-state solution
$q_s(\tau) = A(\zeta,\omega) \cos(\omega \tau + \varphi(\zeta, \omega)) = A\cos(\omega \tau + \varphi).$

The solution of original universal oscillator equation is a superposition (sum) of the transient and steady-state solutions:
$q(\tau) = q_t(\tau) + q_s(\tau).$

## Equivalent systems

Harmonic oscillators occurring in a number of areas of engineering are equivalent in the sense that their mathematical models are identical (see universal oscillator equation above).  Below is a table showing analogous quantities in four harmonic oscillator systems in mechanics and electronics.  If analogous parameters on the same line in the table are given numerically equal values, the behavior of the oscillatorstheir output waveform, resonant frequency, damping factor, etc.are the same.

## Application to a conservative force
The problem of the simple harmonic oscillator occurs frequently in physics, because a mass at equilibrium under the influence of any conservative force, in the limit of small motions, behaves as a simple harmonic oscillator.

A conservative force is one that is associated with a potential energy.  The potential-energy function of a harmonic oscillator is
$V(x) = \tfrac{1}{2} k x^2.$

Given an arbitrary potential-energy function $V(x)$, one can do a Taylor expansion in terms of $x$ around an energy minimum ($x = x_0$) to model the behavior of small perturbations from equilibrium.

$V(x) = V(x_0) + V'(x_0) \cdot (x - x_0) + \tfrac{1}{2} V''(x_0) \cdot (x - x_0)^2 + O(x - x_0)^3.$

Because $V(x_0)$ is a minimum, the first derivative evaluated at $x_0$ must be zero, so the linear term drops out:
$V(x) = V(x_0) + \tfrac{1}{2} V''(x_0) \cdot (x - x_0)^2 + O(x - x_0)^3.$

The constant term  is arbitrary and thus may be dropped, and a coordinate transformation allows the form of the simple harmonic oscillator to be retrieved:
$V(x) \approx \tfrac{1}{2} V''(0) \cdot x^2 = \tfrac{1}{2} k x^2.$

Thus, given an arbitrary potential-energy function $V(x)$ with a non-vanishing second derivative, one can use the solution to the simple harmonic oscillator to provide an approximate solution for small perturbations around the equilibrium point.

## Examples

### Simple pendulum

Assuming no damping, the differential equation governing a simple pendulum of length $l$, where $g$ is the local acceleration of gravity, is
$\frac{d^2\theta}{dt^2} + \frac{g}{l}\sin\theta = 0.$

If the maximal displacement of the pendulum is small, we can use the approximation $\sin\theta \approx \theta$ and instead consider the equation
$\frac{d^2\theta}{dt^2} + \frac{g}{l}\theta = 0.$

The general solution to this differential equation is
$\theta(t) = A \cos\left(\sqrt{\frac{g}{l}} t + \varphi \right),$
where $A$ and $\varphi$ are constants that depend on the initial conditions.
Using as initial conditions $\theta(0) = \theta_0$ and $\dot{\theta}(0) = 0$, the solution is given by
$\theta(t) = \theta_0 \cos\left(\sqrt{\frac{g}{l}} t\right),$
where $\theta_0$ is the largest angle attained by the pendulum (that is, $\theta_0$ is the amplitude of the pendulum).  The period, the time for one complete oscillation, is given by the expression
$\tau = 2\pi \sqrt\frac{l}{g} = \frac{2\pi}{\omega},$
which is a good approximation of the actual period when $\theta_0$ is small. Notice that in this approximation the period $\tau$ is independent of the amplitude $\theta_0$. In the above equation, $\omega$ represents the angular frequency.

### Spring/mass system

When a spring is stretched or compressed by a mass, the spring develops a restoring force. Hooke's law gives the relationship of the force exerted by the spring when the spring is compressed or stretched a certain length:
$F(t) = -kx(t),$
where *F* is the force, *k* is the spring constant, and *x* is the displacement of the mass with respect to the equilibrium position. The minus sign in the equation indicates that the force exerted by the spring always acts in a direction that is opposite to the displacement (i.e. the force always acts towards the zero position), and so prevents the mass from flying off to infinity.

By using either force balance or an energy method, it can be readily shown that the motion of this system is given by the following differential equation:
$F(t) = -kx(t) = m \frac{\mathrm{d}^2}{\mathrm{d} t^2} x(t) = ma,$
the latter being Newton's second law of motion.

If the initial displacement is *A*, and there is no initial velocity, the solution of this equation is given by
$x(t) = A \cos \left( \sqrt{\frac{k}{m}} t \right).$

Given an ideal massless spring, $m$ is the mass on the end of the spring. If the spring itself has mass, its effective mass must be included in $m$.

#### Energy variation in the spring–damping system
In terms of energy, all systems have two types of energy: potential energy and kinetic energy. When a spring is stretched or compressed, it stores elastic potential energy, which is then transferred into kinetic energy. The potential energy within a spring is determined by the equation $U = \frac{1}{2}kx^2.$

When the spring is stretched or compressed, kinetic energy of the mass gets converted into potential energy of the spring. By conservation of energy, assuming the datum is defined at the equilibrium position, when the spring reaches its maximal potential energy, the kinetic energy of the mass is zero. When the spring is released, it tries to return to equilibrium, and all its potential energy converts to kinetic energy of the mass.

## Definition of terms
