# Maxwell–Boltzmann distribution

In physics (in particular in statistical mechanics), the **Maxwell–Boltzmann distribution**, or **Maxwell(ian) distribution**, is a particular probability distribution named after James Clerk Maxwell and Ludwig Boltzmann.

It was first defined and used for describing particle speeds in idealized gases, where the particles move freely inside a stationary container without interacting with one another, except for very brief collisions in which they exchange energy and momentum with each other or with their thermal environment. The term "particle" in this context refers to gaseous particles only (atoms or molecules), and the system of particles is assumed to have reached thermodynamic equilibrium. The energies of such particles follow what is known as Maxwell–Boltzmann statistics, and the statistical distribution of speeds is derived by equating particle energies with kinetic energy.

Mathematically, the Maxwell–Boltzmann distribution is the chi distribution with three degrees of freedom (the components of the velocity vector in Euclidean space), with a scale parameter measuring speeds in units proportional to the square root of $T/m$ (the ratio of temperature and particle mass).

The Maxwell–Boltzmann distribution is a result of the kinetic theory of gases, which provides a simplified explanation of many fundamental gaseous properties, including pressure and diffusion. The Maxwell–Boltzmann distribution applies fundamentally to particle velocities in three dimensions, but turns out to depend only on the speed (the magnitude of the velocity) of the particles. A particle speed probability distribution indicates which speeds are more likely: a randomly chosen particle will have a speed selected randomly from the distribution, and is more likely to be within one range of speeds than another. The kinetic theory of gases applies to the classical ideal gas, which is an idealization of real gases. In real gases, there are various effects (e.g., van der Waals interactions, vortical flow, relativistic speed limits, and quantum exchange interactions) that can make their speed distribution different from the Maxwell–Boltzmann form. However, rarefied gases at ordinary temperatures behave very nearly like an ideal gas and the Maxwell speed distribution is an excellent approximation for such gases. This is also true for ideal plasmas, which are ionized gases of sufficiently low density.

The distribution was first derived by Maxwell in 1860 on heuristic grounds. Boltzmann later, in the 1870s, carried out significant investigations into the physical origins of this distribution. The distribution can be derived on the ground that it maximizes the entropy of the system. A list of derivations are:

- Maximum entropy probability distribution in the phase space, with the constraint of conservation of average energy $\langle H \rangle = E;$
- Canonical ensemble.

## Distribution function
For a system containing a large number of identical non-interacting, non-relativistic classical particles in thermodynamic equilibrium, the fraction of the particles within an infinitesimal element of the three-dimensional velocity space , centered on a velocity vector $\mathbf{v}$ of magnitude $v$, is given by
$f(\mathbf{v}) ~ d^3\mathbf{v} = \biggl[\frac{m}{2 \pi k_\text{B}T}\biggr]^{{3}/{2}} \, \exp\left(-\frac{mv^2}{2k_\text{B}T}\right) ~ d^3\mathbf{v},$
where:
- is the particle mass;
- is the Boltzmann constant;
- is thermodynamic temperature;
- $f(\mathbf{v})$ is a probability distribution function, properly normalized so that $\int f(\mathbf{v}) \, d^3\mathbf{v}$ over all velocities is unity.

One can write the element of velocity space as $d^3\mathbf{v} = dv_x \, dv_y \, dv_z$, for velocities in a standard Cartesian coordinate system, or as $d^3\mathbf{v} = v^2 \, dv \, d\Omega$ in a standard spherical coordinate system, where $d\Omega = \sin{\theta} ~ d\phi ~ d\theta$ is an element of solid angle and $v^2 = |\mathbf{v}|^2 = v_x^2 + v_y^2 + v_z^2$.

Alternately, the distribution function can also be written in momentum space as$f(\mathbf{p}) \, d^3\mathbf{p} = \left[\frac{1}{2\pi m k_\text{B}T}\right]^{3/2} \exp\left(-\frac{p^2}{2 m k_\text{B}T}\right) \, d^3\mathbf{p}$where $\mathbf{p} = m \mathbf{v}$ is the momentum vector.

The Maxwellian distribution function for particles moving in only one direction, if this direction is , is a normal distribution with a standard deviation of $\sqrt{k_\text{B}T / m}$:
$f(v_x) ~dv_x = \sqrt{\frac{m}{2 \pi k_\text{B}T}} \, \exp\left(-\frac{mv_x^2}{2k_\text{B}T}\right) ~ dv_x,$
which can be obtained by integrating the three-dimensional form given above over  and .

Recognizing the symmetry of $f(v)$, one can integrate over solid angle and write a probability distribution of speeds as the function

$f(v) = \biggl[\frac{m}{2 \pi k_\text{B}T}\biggr]^{{3}/{2}} \, 4\pi v^2 \exp\left(-\frac{mv^2}{2k_\text{B}T}\right).$

This probability density function gives the probability, per unit speed, of finding the particle with a speed near . This equation is simply the Maxwell–Boltzmann distribution (given in the infobox) with distribution parameter $a = \sqrt{k_\text{B}T/m}\,.$
The Maxwell–Boltzmann distribution is equivalent to the chi distribution with three degrees of freedom and scale parameter $a = \sqrt{k_\text{B}T/m}\,.$

The simplest ordinary differential equation satisfied by the distribution is:
$\begin{align}
0 &= k_\text{B}T v f'(v) + f(v) \left(mv^2 - 2k_\text{B}T\right), \\[4pt]
f(1) &= \sqrt{\frac{2}{\pi}} \, \biggl[\frac{m}{k_\text{B} T}\biggr]^{3/2} \exp\left(-\frac{m}{2k_\text{B}T}\right);
\end{align}$

or in unitless presentation:
$\begin{align}
0 &= a^2 x f'(x) + \left(x^2-2 a^2\right) f(x), \\[4pt]
f(1) &= \frac{1}{a^3} \sqrt{\frac{2}{\pi }} \exp\left(-\frac{1}{2 a^2} \right).
\end{align}$

With the Darwin–Fowler method of mean values, the Maxwell–Boltzmann distribution is obtained as an exact result.

## Relaxation to the 2D Maxwell–Boltzmann distribution
For particles confined to move in a plane, the speed distribution is given by

$P(s < |\mathbf{v}| < s {+} ds) = \frac{ms}{k_\text{B}T}\exp\left(-\frac{ms^2}{2k_\text{B}T}\right) ds$

This distribution is used for describing systems in equilibrium. However, most systems do not start out in their equilibrium state. The evolution of a system towards its equilibrium state is governed by the Boltzmann equation. The equation predicts that for short range interactions, the equilibrium velocity distribution will follow a Maxwell–Boltzmann distribution. To the right is a molecular dynamics (MD) simulation in which 900&nbsp;hard sphere particles are constrained to move in a rectangle. They interact via perfectly elastic collisions. The system is initialized out of equilibrium, but the velocity distribution (in blue) quickly converges to the 2D Maxwell–Boltzmann distribution (in orange).

## Typical speeds

The mean speed $\langle v \rangle$, most probable speed (mode) , and root-mean-square speed $\sqrt{\langle v^2 \rangle}$ can be obtained from properties of the Maxwell distribution.

This works well for nearly ideal, monatomic gases like helium, but also for molecular gases like diatomic oxygen. This is because despite the larger heat capacity (larger internal energy at the same temperature) due to their larger number of degrees of freedom, their translational kinetic energy (and thus their speed) is unchanged.

In summary, the typical speeds are related as follows:
$v_\text{p} \approx 88.6\%\ \langle v \rangle < \langle v \rangle < 108.5\%\ \langle v \rangle \approx v_\text{rms}.$

The root mean square speed is directly related to the speed of sound  in the gas, by
$c = \sqrt{\frac{\gamma}{3}} \ v_\mathrm{rms} = \sqrt{\frac{f+2}{3f}}\ v_\mathrm{rms} = \sqrt{\frac{f+2}{2f}}\ v_\text{p} ,$
where $\gamma = 1 + \frac{2}{f}$ is the adiabatic index,  is the number of degrees of freedom of the individual gas molecule. For the example above, diatomic nitrogen (approximating air) at , $f = 5$ and
$c = \sqrt{\frac{7}{15}}v_\mathrm{rms} \approx 68\%\ v_\mathrm{rms} \approx 84\%\ v_\text{p} \approx 353\ \mathrm{m/s},$
the true value for air can be approximated by using the average molar weight of air (), yielding  at  (corrections for variable humidity are of the order of 0.1% to 0.6%).

The average relative velocity
$\begin{align}
v_\text{rel} \equiv \langle |\mathbf{v}_1 - \mathbf{v}_2| \rangle
&= \int \! d^3\mathbf{v}_1 \, d^3\mathbf{v}_2 \left|\mathbf{v}_1 - \mathbf{v}_2\right| f(\mathbf{v}_1) f(\mathbf{v}_2) \\[2pt]
&= \frac{4}{\sqrt{\pi}}\sqrt{\frac{k_\text{B}T}{m}}
= \sqrt{2}\langle v \rangle 
\end{align}$
where the three-dimensional velocity distribution is
$f(\mathbf{v}) \equiv \left[\frac{2\pi k_\text{B}T}{m}\right]^{-3/2} \exp\left(-\frac{1}{2}\frac{m\mathbf{v}^2}{k_\text{B}T} \right).$

The integral can easily be done by changing to coordinates $\mathbf{u} = \mathbf{v}_1-\mathbf{v}_2$ and $\mathbf{U} = \tfrac{1}{2}(\mathbf{v}_1 + \mathbf{v}_2).$

## Limitations
The Maxwell–Boltzmann distribution assumes that the velocities of individual particles are much less than the speed of light, i.e. that $T \ll \frac{m c^2}{k_\text{B}}$. For electrons, the temperature of electrons must be $T_e \ll 5.93 \times 10^9~\mathrm{K}$. For distribution of speeds of relativistic particles, see Maxwell–Jüttner distribution.

## Derivation and related distributions
### Maxwell–Boltzmann statistics

The original derivation in 1860 by James Clerk Maxwell was an argument based on molecular collisions of the Kinetic theory of gases as well as certain symmetries in the speed distribution function; Maxwell also gave an early argument that these molecular collisions entail a tendency towards equilibrium. After Maxwell, Ludwig Boltzmann in 1872 also derived the distribution on mechanical grounds and argued that gases should over time tend toward this distribution, due to collisions (see H-theorem). He later (1877) derived the distribution again under the framework of statistical thermodynamics. The derivations in this section are along the lines of Boltzmann's 1877 derivation, starting with a result known as Maxwell–Boltzmann statistics (from statistical thermodynamics). Maxwell–Boltzmann statistics gives the average number of particles found in a given single-particle microstate. Under certain assumptions, the logarithm of the fraction of particles in a given microstate is linear in the ratio of the energy of that state to the temperature of the system: there are constants $k$ and $C$ such that, for all $i$,
$-\log \left(\frac{N_i}{N}\right) = \frac{1}{k}\cdot\frac{E_i}{T} + C.$
The assumptions of this equation are that the particles do not interact, and that they are classical; this means that each particle's state can be considered independently from the other particles' states. Additionally, the particles are assumed to be in thermal equilibrium.

This relation can be written as an equation by introducing a normalizing factor:

where:
- is the expected number of particles in the single-particle microstate ,
- is the total number of particles in the system,
- is the energy of microstate ,
- the sum over index  takes into account all microstates,
- is the equilibrium temperature of the system,
- is the Boltzmann constant.
The denominator in  is a normalizing factor so that the ratios $N_i:N$  add up to unity — in other words it is a kind of partition function (for the single-particle system, not the usual partition function of the entire system).

Because velocity and speed are related to energy, Equation () can be used to derive relationships between temperature and the speeds of gas particles. All that is needed is to discover the density of microstates in energy, which is determined by dividing up momentum space into equal sized regions.

### Distribution for the momentum vector

The potential energy is taken to be zero, so that all energy is in the form of kinetic energy.
The relationship between kinetic energy and momentum for massive non-relativistic particles is

where  is the square of the momentum vector . We may therefore rewrite Equation () as:

where:
- is the partition function, corresponding to the denominator in ;
- is the molecular mass of the gas;
- is the thermodynamic temperature;
- is the Boltzmann constant.
This distribution of  is proportional to the probability density function  for finding a molecule with these values of momentum components, so:

The normalizing constant  can be determined by recognizing that the probability of a molecule having *some* momentum must be 1.
Integrating the exponential in  over all , , and  yields a factor of
$\iiint_{-\infty}^{+\infty} \exp\left(-\frac{p_x^2 + p_y^2 + p_z^2}{2m k_\text{B}T}\right) dp_x\, dp_y\, dp_z
= \Bigl[ \sqrt{\pi} \sqrt{2m k_\text{B}T} \Bigr]^3$

So that the normalized distribution function is:

The distribution is seen to be the product of three independent normally distributed variables $p_x$, $p_y$, and $p_z$, with variance $m k_\text{B}T$. Additionally, it can be seen that the magnitude of momentum will be distributed as a Maxwell–Boltzmann distribution, with $a = \sqrt{m k_\text{B}T}$. The Maxwell–Boltzmann distribution for the momentum (or equally for the velocities) can be obtained more fundamentally using the H-theorem at equilibrium within the Kinetic theory of gases framework.

### Distribution for the energy

The energy distribution is found imposing

where $d^3 \mathbf p$ is the infinitesimal phase-space volume of momenta corresponding to the energy interval .
Making use of the spherical symmetry of the energy-momentum dispersion relation $E = \tfrac{| \mathbf p|^2}{2m},$ this can be expressed in terms of  as

Using then () in (), and expressing everything in terms of the energy , we get
$\begin{align}
f_E(E) \, dE &= \left[\frac{1}{2\pi m k_\text{B}T}\right]^{3/2} \exp\left(-\frac{E}{k_\text{B}T}\right) 4 \pi m \sqrt{2mE} \ dE \\[1ex]
 &= 2 \sqrt{\frac{E}{\pi}} \, \left[\frac{1}{k_\text{B}T}\right]^{3/2} \exp\left(-\frac{E}{k_\text{B}T}\right) \, dE
\end{align}$
and finally

Since the energy is proportional to the sum of the squares of the three normally distributed momentum components, this energy distribution can be written equivalently as a gamma distribution, using a shape parameter, $k_\text{shape} = 3/2$ and a scale parameter, $\theta_\text{scale} = k_\text{B}T.$

Using the equipartition theorem, given that the energy is evenly distributed among all three degrees of freedom in equilibrium, we can also split $f_E(E) \, dE$ into a set of chi-squared distributions, where the energy per degree of freedom,  is distributed as a chi-squared distribution with one degree of freedom,
$f_\varepsilon(\varepsilon)\,d\varepsilon
= \sqrt{\frac{1}{\pi\varepsilon k_\text{B}T}} ~ \exp\left(-\frac{\varepsilon}{k_\text{B}T}\right)\,d\varepsilon$

At equilibrium, this distribution will hold true for any number of degrees of freedom. For example, if the particles are rigid mass dipoles of fixed dipole moment, they will have three translational degrees of freedom and two additional rotational degrees of freedom. The energy in each degree of freedom will be described according to the above chi-squared distribution with one degree of freedom, and the total energy will be distributed according to a chi-squared distribution with five degrees of freedom. This has implications in the theory of the specific heat of a gas.

### Distribution for the velocity vector

Recognizing that the velocity probability density  is proportional to the momentum probability density function by

$f_\mathbf{v} d^3\mathbf{v} = f_\mathbf{p} \left(\frac{dp}{dv}\right)^3 d^3\mathbf{v}$

and using  we get

which is the Maxwell–Boltzmann velocity distribution. The probability of finding a particle with velocity in the infinitesimal element  about velocity  is

$f_\mathbf{v}{\left(v_x, v_y, v_z\right)}\, dv_x\, dv_y\, dv_z.$

Like the momentum, this distribution is seen to be the product of three independent normally distributed variables $v_x$, $v_y$, and $v_z$, but with variance $k_\text{B}T / m$.
It can also be seen that the Maxwell–Boltzmann velocity distribution for the vector velocity
is the product of the distributions for each of the three directions:
$f_\mathbf{v}{\left(v_x, v_y, v_z\right)} = f_v (v_x)f_v (v_y)f_v (v_z)$
where the distribution for a single direction is
$f_v (v_i) =
\sqrt{\frac{m}{2 \pi k_\text{B}T}}
\exp \left(-\frac{mv_i^2}{2k_\text{B}T}\right).$

Each component of the velocity vector has a normal distribution with mean $\mu_{v_x} = \mu_{v_y} = \mu_{v_z} = 0$ and standard deviation $\sigma_{v_x} = \sigma_{v_y} = \sigma_{v_z} = \sqrt{k_\text{B}T / m}$, so the vector has a 3-dimensional normal distribution, a particular kind of multivariate normal distribution, with mean $\mu_{\mathbf{v}} = \mathbf{0}$ and covariance $\Sigma_{\mathbf{v}} = \left(\frac{k_\text{B}T}{m}\right)I$, where $I$ is the  identity matrix.

A notable property of the distribution for the velocity vector is direction-independence, which means that velocity components are normally distributed in any selected direction, not only in three base directions $x$, $y$, and $z$.

### Distribution for the speed

The Maxwell–Boltzmann distribution for the speed follows immediately from the distribution of the velocity vector, above. Note that the speed is
$v = \sqrt{v_x^2 + v_y^2 + v_z^2}$
and the volume element in spherical coordinates
$dv_x\, dv_y\, dv_z = v^2 \sin \theta\, dv\, d\theta\, d\phi = v^2 \, dv \, d\Omega$
where $\phi$ and $\theta$ are the spherical coordinate angles of the velocity vector. Integration of the probability density function of the velocity over the solid angles $d\Omega$ yields an additional factor of $4\pi$.
The speed distribution with substitution of the speed for the sum of the squares of the vector components:

## In ''n''-dimensional space
In -dimensional space, Maxwell–Boltzmann distribution becomes:
$f(\mathbf{v}) ~ d^n\mathbf{v} = \biggl[\frac{m}{2 \pi k_\text{B}T}\biggr]^{n/2} \exp\left(-\frac{m|\mathbf{v}|^2}{2k_\text{B}T}\right) ~d^n\mathbf{v}$

Speed distribution becomes:
$f(v) ~ dv = A \exp\left(-\frac{mv^2}{2k_\text{B} T}\right)  v^{n-1} ~ dv$
where $A$ is a normalizing constant.

The following integral result is useful:
$\begin{align}
\int_{0}^{\infty} v^a \exp\left(-\frac{mv^2}{2k_\text{B} T}\right) dv  
&= \left[\frac{2k_\text{B} T}{m}\right]^\frac{a+1}{2} \int_{0}^{\infty} e^{-x}x^{a/2} \, dx^{1/2} \\[2pt]
&= \left[\frac{2k_\text{B} T}{m}\right]^\frac{a+1}{2} \int_{0}^{\infty} e^{-x}x^{a/2}\frac{x^{-1/2}}{2} \, dx \\[2pt]
&= \left[\frac{2k_\text{B} T}{m}\right]^\frac{a+1}{2} \frac{\Gamma{\left(\frac{a+1}{2}\right)}}{2}
\end{align}$
where $\Gamma(z)$ is the Gamma function. This result can be used to calculate the moments of speed distribution function:
$\langle v \rangle 
= \frac
{\displaystyle \int_{0}^{\infty} v \cdot v^{n-1} \exp\left(-\tfrac{mv^2}{2k_\text{B} T}\right) \, dv}
{\displaystyle \int_{0}^{\infty} v^{n-1} \exp\left(-\tfrac{mv^2}{2k_\text{B} T}\right) \, dv}
= \sqrt{\frac{2k_\text{B} T}{m}} ~~ \frac{\Gamma{\left(\frac{n+1}{2}\right)}}{\Gamma{\left(\frac{n}{2}\right)}}$
which is the mean speed itself $v_\mathrm{avg} = \langle v \rangle = \sqrt{\frac{2k_\text{B} T}{m}} \  \frac{\Gamma \left(\frac{n+1}{2}\right)}{\Gamma \left(\frac{n}{2}\right)}.$

$\begin{align}
\langle v^2 \rangle 
&= \frac
{\displaystyle\int_{0}^{\infty} v^2 \cdot v^{n-1} \exp\left(-\tfrac{mv^2}{2k_\text{B} T}\right) \, dv}
{\displaystyle\int_{0}^{\infty} v^{n-1} \exp\left(-\tfrac{mv^2}{2k_\text{B}T}\right) \, dv} \\[1ex]
&= \left[\frac{2k_\text{B}T}{m}\right] \frac{\Gamma {\left(\frac{n+2}{2}\right)}}{\Gamma {\left(\frac{n}{2}\right)}} \\[1.2ex]
&= \left[\frac{2k_\text{B}T}{m}\right] \frac{n}{2} = \frac{n k_\text{B}T}{m}
\end{align}$
which gives root-mean-square speed  $v_\text{rms} = \sqrt{\langle v^2 \rangle} = \sqrt{\frac{n k_\text{B}T}{m}}.$

The derivative of speed distribution function:
$\frac{df(v)}{dv} = A \exp\left(-\frac{mv^2}{2k_\text{B}T}\right) \biggl[-\frac{mv}{k_\text{B}T} v^{n-1}+(n-1)v^{n-2}\biggr] = 0$

This yields the most probable speed (mode) $v_\text{p} = \sqrt{\left(n-1\right) k_\text{B}T/m}.$

## Extension to real gases

The derivations show that the validity of the Maxwell–Boltzmann velocity distribution is limited to ideal gases. A generalization of the formula to all gases (ideal and real alike) is known, its derivation starts from the fact that the properties of both ideal and real gases must be independent of the direction. The formula obtained contains $pV_\text{m}$ terms instead of $RT$, where $p$ is the pressure, $V_\text{m}$ is the molar volume of the gas sample:

$f(v) = \biggl[\frac{M}{2 \pi pV_\text{m}}\biggr]^{{3}/{2}} \, 4\pi v^2 \exp\left(-\frac{Mv^2}{2pV_\text{m}}\right).$
